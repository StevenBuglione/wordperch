//! Pairing a TV and its sessions (Kotlin `display/DisplayPairing.kt`).

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::Serialize;
use wordperch_crypto::tokens::verifier;

use crate::permissions::ReaderPermissions;
use crate::{Error, Result, secret_token};

/// How long a pairing code lasts.
const PAIRING_SECONDS: i64 = 600;
/// How long a TV may repeat its exchange after its answer was lost, and get the same device back.
const REPLAY_SECONDS: i64 = 120;
/// A paired TV's session: thirty days from the exchange, never renewed.
pub const SESSION_SECONDS: i64 = 30 * 24 * 3600;

/// `POST /pairings`' answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub id: String,
    pub code: String,
    pub proof: String,
    pub expires_at: i64,
}

/// A pairing a reader's phone is about to approve.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

/// A paired TV. `permissions` is only filled in on the TV's own view of itself, and is written as `null` otherwise.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
    pub permissions: Option<ReaderPermissions>,
}

fn failure(code: &'static str) -> Error {
    Error::Failure(code)
}

/// A random version 4 UUID, written as Java's `UUID.toString()` writes one.
fn uuid() -> Result<String> {
    let mut b = [0_u8; 16];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex = wordperch_crypto::tokens::to_hex(&b);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// A new pairing for a TV called `name`.
pub fn create(db: &Transaction<'_>, name: &str, now: i64) -> Result<Code> {
    prune(db, now)?;
    let pending: i64 = db.query_row("SELECT count(*) FROM display_pairing", [], |row| row.get(0))?;
    if pending >= 200 {
        return Err(failure("display_pairing_limit"));
    }
    let id = uuid()?;
    let proof = secret_token()?;
    for _ in 0..5 {
        let code = wordperch_crypto::tokens::pairing_code().map_err(|e| Error::Random(e.to_string()))?;
        let inserted = db.execute(
            "INSERT OR IGNORE INTO display_pairing VALUES(?,?,?,?,?,NULL)",
            params![
                id,
                verifier(&code).as_slice(),
                verifier(&proof).as_slice(),
                name,
                now + PAIRING_SECONDS
            ],
        )?;
        if inserted == 1 {
            return Ok(Code {
                id,
                code,
                proof,
                expires_at: now + PAIRING_SECONDS,
            });
        }
    }
    Err(failure("display_pairing_limit"))
}

/// The unapproved pairing a code names.
pub fn inspect(db: &Connection, code: &str, now: i64) -> Result<Candidate> {
    db.query_row(
        "SELECT id,name,expires_at FROM display_pairing WHERE code_digest=? AND expires_at>? AND principal_id IS NULL",
        params![verifier(code).as_slice(), now],
        |row| {
            Ok(Candidate {
                id: row.get(0)?,
                name: row.get(1)?,
                expires_at: row.get(2)?,
            })
        },
    )
    .optional()?
    .ok_or(failure("display_pairing_invalid"))
}

/// The reader `user` approves pairing `id`, which `code` must name.
pub fn approve(db: &Transaction<'_>, user: &str, id: &str, code: &str, now: i64) -> Result<()> {
    if inspect(db, code, now)?.id != id {
        return Err(failure("display_pairing_invalid"));
    }
    db.execute(
        "UPDATE display_pairing SET principal_id=? WHERE id=?",
        params![user, id],
    )?;
    Ok(())
}

/// A TV approved from an identity-provider sign-in ends when that sign-in does.
pub fn record_provider_sign_in(db: &Transaction<'_>, reader_token: &str, pairing: &str) -> Result<()> {
    db.execute(
        "INSERT INTO oidc_sign_in_display(device_id,sign_in)
         SELECT ?,id FROM oidc_sign_in WHERE reader_session=?
         ON CONFLICT(device_id) DO UPDATE SET sign_in=excluded.sign_in,expires_at=NULL",
        params![pairing, verifier(reader_token).as_slice()],
    )?;
    Ok(())
}

/// The TV exchanges its proof for a session once its pairing is approved. Repeating it soon after gives a new token
/// for the same device.
pub fn redeem(db: &Transaction<'_>, id: &str, proof: &str, now: i64) -> Result<(Device, String)> {
    let row = db
        .query_row(
            "SELECT p.principal_id,p.name,r.active,a.connection_id
             FROM display_pairing p LEFT JOIN library_reader r ON r.id=p.principal_id
             LEFT JOIN library_active_source a ON a.connection_id=r.connection_id
             WHERE p.id=? AND p.proof_digest=? AND p.expires_at>?",
            params![id, verifier(proof).as_slice(), now],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<i64>>(2)?.unwrap_or(0) != 0,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()?
        .ok_or(failure("display_pairing_invalid"))?;
    let (principal, name, active, connection) = row;
    let principal = principal.ok_or(failure("display_pairing_pending"))?;
    if !active || connection.is_none() {
        return Err(failure("display_pairing_invalid"));
    }
    let token = secret_token()?;
    let device = Device {
        id: id.to_owned(),
        name,
        expires_at: now + SESSION_SECONDS,
        permissions: None,
    };
    db.execute(
        "INSERT INTO display_device VALUES(?,?,?,?,?)
         ON CONFLICT(id) DO UPDATE SET verifier=excluded.verifier, expires_at=excluded.expires_at",
        params![
            device.id,
            principal,
            device.name,
            verifier(&token).as_slice(),
            device.expires_at
        ],
    )?;
    db.execute(
        "UPDATE display_pairing SET expires_at=min(expires_at,?) WHERE id=?",
        params![now + REPLAY_SECONDS, id],
    )?;
    Ok((device, token))
}

/// The TV drops its unapproved code.
pub fn cancel(db: &Transaction<'_>, id: &str, proof: &str) -> Result<()> {
    db.execute(
        "DELETE FROM display_pairing WHERE id=? AND proof_digest=? AND principal_id IS NULL",
        params![id, verifier(proof).as_slice()],
    )?;
    Ok(())
}

/// The reader's paired TVs, newest session first.
pub fn list(db: &Connection, user: &str, now: i64) -> Result<Vec<Device>> {
    let mut query =
        db.prepare("SELECT id,name,expires_at FROM display_device WHERE principal_id=? AND expires_at>? ORDER BY expires_at DESC,id")?;
    let rows = query.query_map(params![user, now], |row| {
        Ok(Device {
            id: row.get(0)?,
            name: row.get(1)?,
            expires_at: row.get(2)?,
            permissions: None,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// The reader removes one of their TVs.
pub fn revoke(db: &Transaction<'_>, user: &str, id: &str) -> Result<()> {
    if db.execute(
        "DELETE FROM display_device WHERE principal_id=? AND id=?",
        params![user, id],
    )? != 1
    {
        return Err(failure("display_not_found"));
    }
    db.execute("DELETE FROM display_pairing WHERE id=?", [id])?;
    Ok(())
}

/// The TV's view of itself, with its reader's permissions.
pub fn current(db: &Connection, token: &str, now: i64) -> Result<Device> {
    let digest = verifier(token);
    let mut device = db
        .query_row(
            "SELECT d.id,d.name,d.expires_at FROM display_device d JOIN library_reader r ON r.id=d.principal_id
             JOIN library_active_source a ON a.connection_id=r.connection_id
             WHERE d.verifier=? AND d.expires_at>? AND r.active=1",
            params![digest.as_slice(), now],
            |row| {
                Ok(Device {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    expires_at: row.get(2)?,
                    permissions: None,
                })
            },
        )
        .optional()?
        .ok_or(failure("sign_in_required"))?;
    let principal: Option<String> = db
        .query_row(
            "SELECT principal_id FROM display_device WHERE verifier=? AND expires_at>?",
            params![digest.as_slice(), now],
            |row| row.get(0),
        )
        .optional()?;
    device.permissions = principal.map(|p| crate::permissions::read(db, &p)).transpose()?;
    Ok(device)
}

/// The TV signs out.
pub fn sign_out(db: &Transaction<'_>, token: &str) -> Result<()> {
    let digest = verifier(token);
    db.execute(
        "DELETE FROM display_pairing WHERE id IN (SELECT id FROM display_device WHERE verifier=?)",
        [digest.as_slice()],
    )?;
    db.execute("DELETE FROM display_device WHERE verifier=?", [digest.as_slice()])?;
    Ok(())
}

fn prune(db: &Connection, now: i64) -> Result<()> {
    db.execute("DELETE FROM display_pairing WHERE expires_at<=?", [now])?;
    db.execute("DELETE FROM display_device WHERE expires_at<=?", [now])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn uuids_look_like_java() {
        let id = super::uuid().unwrap();
        let shape = regex_lite(&id);
        assert!(shape, "{id}");
    }

    fn regex_lite(id: &str) -> bool {
        let parts: Vec<_> = id.split('-').collect();
        parts.iter().map(|p| p.len()).collect::<Vec<_>>() == [8, 4, 4, 4, 12]
            && id
                .bytes()
                .all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && parts[2].starts_with('4')
    }
}

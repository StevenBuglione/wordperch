mod lent;
mod service;
mod turn;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;

use crate::{Error, Result, secret_token};
pub(crate) use lent::only_plans;
pub use lent::{lend_ai, lending_ai, lends_ai, pays_by_use};
pub use turn::{answer, ask_first, asking_first, leave, take};
pub use wordperch_accounts_api::display::{Candidate, Code, Device, Lending, Lent, SESSION_SECONDS, Turn, Wishes};

const PAIRING_SECONDS: i64 = 600;
const REPLAY_SECONDS: i64 = 120;
fn failure(code: &'static str) -> Error {
    Error::Failure(code)
}

pub fn create(db: &Transaction<'_>, name: &str, now: i64) -> Result<Code> {
    prune(db, now)?;
    let pending: i64 = db.query_row_cached("SELECT count(*) FROM display_pairing", [], |row| row.get(0))?;
    if pending >= 200 {
        return Err(failure("display_pairing_limit"));
    }
    let id = crate::uuid()?;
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

pub fn inspect(db: &Connection, code: &str, now: i64) -> Result<Candidate> {
    db.query_row_cached(
        "SELECT id,name,expires_at FROM display_pairing WHERE code_digest=? AND expires_at>? AND principal_id IS NULL",
        params![verifier(code).as_slice(), now],
        |row| {
            Ok(Candidate {
                id: row.get(0)?,
                name: row.get(1)?,
                expires_at: row.get(2)?,
                ai: None,
                ai_by_use: None,
            })
        },
    )
    .optional()?
    .ok_or(failure("display_pairing_invalid"))
}

pub fn approve(db: &Transaction<'_>, user: &str, id: &str, code: &str, wishes: Wishes, now: i64) -> Result<()> {
    if inspect(db, code, now)?.id != id {
        return Err(failure("display_pairing_invalid"));
    }
    db.execute(
        "UPDATE display_pairing SET principal_id=? WHERE id=?",
        params![user, id],
    )?;
    let ai = lent::kept(db, user, None, wishes.ai)?;
    turn::expect(db, user, id, wishes.ask_first, ai)
}

pub fn record_provider_sign_in(db: &Transaction<'_>, reader_token: &str, pairing: &str) -> Result<()> {
    db.execute(
        "INSERT INTO oidc_sign_in_display(device_id,sign_in)
         SELECT ?,id FROM oidc_sign_in WHERE reader_session=?
         ON CONFLICT(device_id) DO UPDATE SET sign_in=excluded.sign_in,expires_at=NULL",
        params![pairing, verifier(reader_token).as_slice()],
    )?;
    Ok(())
}

pub fn redeem(db: &Transaction<'_>, id: &str, proof: &str, now: i64) -> Result<(Device, String)> {
    let row = db
        .query_row_cached(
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
    if (!active || connection.is_none()) && !crate::reader::native_access(db, &principal)? {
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
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,?)
         ON CONFLICT(id) DO UPDATE SET verifier=excluded.verifier, expires_at=excluded.expires_at,
         last_active_at=excluded.last_active_at",
        params![
            device.id,
            principal,
            device.name,
            verifier(&token).as_slice(),
            device.expires_at,
            now
        ],
    )?;
    db.execute(
        "UPDATE display_pairing SET expires_at=min(expires_at,?) WHERE id=?",
        params![now + REPLAY_SECONDS, id],
    )?;
    Ok((device, token))
}

pub fn cancel(db: &Transaction<'_>, id: &str, proof: &str) -> Result<()> {
    db.execute(
        "DELETE FROM display_pairing WHERE id=? AND proof_digest=? AND principal_id IS NULL",
        params![id, verifier(proof).as_slice()],
    )?;
    Ok(())
}

pub fn list(db: &Connection, user: &str, now: i64) -> Result<Vec<Device>> {
    let mut query = db.prepare_cached(
        "SELECT id,name,expires_at FROM display_device WHERE principal_id=? AND expires_at>?
         AND (last_active_at IS NOT NULL OR id NOT IN (SELECT id FROM display_pairing)) ORDER BY expires_at DESC,id",
    )?;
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

pub fn device_for(db: &Connection, verifier: &[u8]) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT id FROM display_device WHERE verifier=?", [verifier], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn device_name(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT name FROM display_device WHERE id=?", [id], |r| r.get(0))
        .optional()?)
}

pub fn device_principal(db: &Connection, verifier: &[u8], now: i64) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT principal_id FROM display_device WHERE verifier=? AND expires_at>?",
            params![verifier, now],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn current(db: &Connection, token: &str, now: i64) -> Result<Device> {
    let digest = verifier(token);
    let mut device = db
        .query_row_cached(
            "SELECT d.id,d.name,d.expires_at FROM display_device d JOIN library_reader r ON r.id=d.principal_id
             LEFT JOIN library_active_source a ON a.connection_id=r.connection_id
             WHERE d.verifier=? AND d.expires_at>? AND ((r.active=1 AND a.connection_id IS NOT NULL)
             OR (EXISTS(SELECT 1 FROM reader_account WHERE principal_id=r.id)
              AND (EXISTS(SELECT 1 FROM library_member WHERE enabled=1 AND provider IN ('managed','folder','added'))
                OR EXISTS(SELECT 1 FROM added_library WHERE owner_id=r.id))))",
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
        .query_row_cached(
            "SELECT principal_id FROM display_device WHERE verifier=? AND expires_at>?",
            params![digest.as_slice(), now],
            |row| row.get(0),
        )
        .optional()?;
    device.permissions = principal.map(|p| crate::permissions::read(db, &p)).transpose()?;
    Ok(device)
}

pub fn sign_out(db: &Transaction<'_>, token: &str) -> Result<()> {
    let digest = verifier(token);
    db.execute(
        "DELETE FROM display_pairing WHERE id IN (SELECT id FROM display_device WHERE verifier=?1 OR resting=?1)",
        [digest.as_slice()],
    )?;
    db.execute(
        "DELETE FROM display_device WHERE verifier=?1 OR resting=?1",
        [digest.as_slice()],
    )?;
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
        let id = crate::uuid().unwrap();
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

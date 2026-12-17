//! The database half of signing in through the identity provider (Kotlin `auth/SignInRoutes.kt`, the reader session
//! of `Library.signInLinked` and the owner session of `Store.issueOwnerSession`).

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::{verifier, verifier_matches};

use crate::oidc::Identity;
use crate::{Error, Result, identity, owner, reader, secret_token, token_shaped};

/// How long the browser has to come back from the provider.
pub const PENDING_SECONDS: i64 = 10 * 60;

/// Keeps a started sign-in: only the state's and the browser binding's SHA-256 verifiers.
pub fn start(
    db: &Transaction<'_>,
    state: &str,
    binding: &str,
    code_verifier: &str,
    nonce: &str,
    principal: Option<&str>,
    now: i64,
) -> Result<()> {
    db.execute("DELETE FROM oidc_pending WHERE expires_at<=?", [now])?;
    db.execute(
        "INSERT INTO oidc_pending VALUES(?,?,?,?,?,?)",
        params![
            verifier(state).as_slice(),
            verifier(binding).as_slice(),
            code_verifier,
            nonce,
            principal,
            now + PENDING_SECONDS
        ],
    )?;
    Ok(())
}

/// A started sign-in the callback found again.
#[derive(Debug)]
pub struct Pending {
    pub code_verifier: String,
    pub nonce: String,
    /// The reader linking an account, or `None` for a sign-in.
    pub principal: Option<String>,
}

/// Takes the sign-in `state` names, once. `None` unless it is pending, not expired, and `binding` is the cookie of
/// the browser that started it; a state refused for any of those reasons is spent all the same.
pub fn take(db: &Transaction<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>> {
    let row = db
        .query_row(
            "DELETE FROM oidc_pending WHERE state_verifier=? RETURNING binding_verifier,code_verifier,nonce,principal_id,expires_at",
            [verifier(state).as_slice()],
            |row| {
                Ok((
                    reader::column_bytes(row.get_ref(0)?),
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((stored, code_verifier, nonce, principal, expires)) = row else {
        return Ok(None);
    };
    let bound = binding.is_some_and(|b| token_shaped(b) && verifier_matches(b, &stored));
    Ok((expires > now && bound).then_some(Pending {
        code_verifier,
        nonce,
        principal,
    }))
}

fn linked_reader(db: &Connection, identity: &Identity) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT principal_id FROM reader_oidc_identity WHERE issuer=? AND subject=?",
            params![identity.issuer, identity.subject],
            |row| row.get(0),
        )
        .optional()?)
}

/// Links `identity` to the reader who started the link. `false` when another reader already has it.
pub fn link(db: &Transaction<'_>, principal: &str, identity: &Identity, role: &str, now: i64) -> Result<bool> {
    if linked_reader(db, identity)?.is_some_and(|holder| holder != principal) {
        return Ok(false);
    }
    // One account per provider for each reader: linking another replaces the first.
    db.execute(
        "DELETE FROM reader_oidc_identity WHERE principal_id=? AND issuer=?",
        params![principal, identity.issuer],
    )?;
    db.execute(
        "INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,?,?,?)",
        params![identity.issuer, identity.subject, principal, role, now],
    )?;
    Ok(true)
}

/// The reader `identity` signs in: the one it is linked to, or the one the owner named by its verified email, linked
/// now. Records this sign-in on the link and sets the reader's permissions from the provider's groups.
pub fn reader_for(db: &Transaction<'_>, identity: &Identity, role: &str, now: i64) -> Result<Option<String>> {
    let reader = match linked_reader(db, identity)? {
        Some(reader) => Some(reader),
        None => email_match(db, identity, role, now)?,
    };
    let Some(reader) = reader else { return Ok(None) };
    let mut groups = identity.groups.clone();
    groups.sort_by(|a, b| identity::utf16_order(a, b));
    let groups_json = serde_json::to_string(&groups).map_err(|_| Error::Internal("could not write the groups"))?;
    db.execute(
        "UPDATE reader_oidc_identity SET role=?,signed_in_at=?,groups=? WHERE issuer=? AND subject=?",
        params![role, now, groups_json, identity.issuer, identity.subject],
    )?;
    identity::apply_groups(db, &reader, &identity.groups, now)?;
    Ok(Some(reader))
}

/// The reader the owner named by `identity`'s verified email, linked to it now; `None` when no reader has that
/// email, or that reader already has another account at this provider.
fn email_match(db: &Transaction<'_>, identity: &Identity, role: &str, now: i64) -> Result<Option<String>> {
    let Some(email) = &identity.email else { return Ok(None) };
    let Some(reader) = identity::reader_for_email(db, email)? else {
        return Ok(None);
    };
    let taken = db
        .query_row(
            "SELECT 1 FROM reader_oidc_identity WHERE principal_id=? AND issuer=?",
            params![reader, identity.issuer],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if taken {
        return Ok(None);
    }
    db.execute(
        "INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,?,?,?)",
        params![identity.issuer, identity.subject, reader, role, now],
    )?;
    Ok(Some(reader))
}

/// A new reader session for a linked reader (Kotlin's `Library.signInLinked`). Refused with `oidc_reader_inactive`
/// for a reader no longer active, and `source_changed` when no library is active.
pub fn reader_session(db: &Transaction<'_>, principal: &str, now: i64) -> Result<String> {
    let connection = reader::active_connection(db)?.ok_or(Error::Failure("source_changed"))?;
    let active = db
        .query_row(
            "SELECT 1 FROM library_reader WHERE id=? AND connection_id=? AND active=1",
            params![principal, connection],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !active {
        return Err(Error::Failure("oidc_reader_inactive"));
    }
    db.execute("DELETE FROM reader_session WHERE expiry<=?", [now])?;
    let token = secret_token()?;
    db.execute(
        "INSERT INTO reader_session VALUES(?,?,?)",
        params![verifier(&token).as_slice(), principal, now + reader::SESSION_SECONDS],
    )?;
    Ok(token)
}

/// An owner session for someone the provider names an administrator, only once the installation is claimed
/// (Kotlin's `Store.issueOwnerSession`).
pub fn owner_session(db: &Transaction<'_>, now: i64) -> Result<Option<String>> {
    if owner::name(db)?.is_none() {
        return Ok(None);
    }
    let session = secret_token()?;
    db.execute(
        "INSERT INTO admin_session VALUES(?, ?)",
        params![verifier(&session).as_slice(), now + owner::SESSION_SECONDS],
    )?;
    db.execute(
        "INSERT INTO installation_audit(action,occurred_at) VALUES(?,?)",
        params!["owner-oidc-sign-in", now],
    )?;
    Ok(Some(session))
}

/// When the reader linked an account at `issuer`, and when they last signed in with it.
pub fn link_of(db: &Connection, principal: &str, issuer: &str) -> Result<Option<(i64, Option<i64>)>> {
    Ok(db
        .query_row(
            "SELECT linked_at,signed_in_at FROM reader_oidc_identity WHERE principal_id=? AND issuer=?",
            params![principal, issuer],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

/// Unlinks every provider account of the reader.
pub fn unlink(db: &Transaction<'_>, principal: &str) -> Result<()> {
    db.execute("DELETE FROM reader_oidc_identity WHERE principal_id=?", [principal])?;
    Ok(())
}

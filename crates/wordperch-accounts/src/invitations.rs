//! Invitations that admit a new reader (Kotlin `library/ReaderInvitation.kt`).

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::Serialize;
use wordperch_crypto::tokens::verifier;

use crate::{Error, Result};

const LIFETIME: i64 = 60 * 60;
/// How long an expired invitation is kept, so its reader hears that it expired.
const EXPIRED_KEPT: i64 = 7 * 24 * 60 * 60;
const OUTSTANDING: i64 = 20;

/// `ReaderInvitation`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub code: String,
    pub expires_at: i64,
}

/// Kotlin's `Library.invite`: the owner invites the Kavita account `name`.
pub fn invite(
    tx: &Transaction<'_>,
    owner_session: Option<&str>,
    connection: &str,
    name: &str,
    now: i64,
) -> Result<Invitation> {
    if crate::owner::for_session(tx, owner_session, now)?.is_none() {
        return Err(Error::Failure("owner_required"));
    }
    crate::reader::require_active(tx, connection)?;
    tx.execute(
        "DELETE FROM reader_invitation WHERE expires_at<=?",
        [now - EXPIRED_KEPT],
    )?;
    let outstanding: i64 = tx.query_row(
        "SELECT count(*) FROM reader_invitation WHERE connection_id=? AND upstream_name<>? AND expires_at>?",
        params![connection, name, now],
        |row| row.get(0),
    )?;
    if outstanding >= OUTSTANDING {
        return Err(Error::Failure("invitation_limit"));
    }
    let code = crate::secret_token()?;
    let expires_at = now + LIFETIME;
    tx.execute(
        "INSERT INTO reader_invitation VALUES(?,?,?,?)
         ON CONFLICT(connection_id,upstream_name) DO UPDATE SET token_verifier=excluded.token_verifier, expires_at=excluded.expires_at",
        params![verifier(&code).as_slice(), connection, name, expires_at],
    )?;
    Ok(Invitation { code, expires_at })
}

/// Uses up the invitation `code` for the account `name`; false when it doesn't admit them.
pub fn consume(tx: &Transaction<'_>, code: &str, connection: &str, name: &str, now: i64) -> Result<bool> {
    Ok(tx.execute(
        "DELETE FROM reader_invitation WHERE token_verifier=? AND connection_id=? AND upstream_name=? AND expires_at>?",
        params![verifier(code).as_slice(), connection, name, now],
    )? == 1)
}

/// Why `code` didn't admit a reader.
pub fn refusal(db: &Connection, code: &str, connection: &str, now: i64) -> Result<&'static str> {
    let expires: Option<i64> = db
        .query_row(
            "SELECT expires_at FROM reader_invitation WHERE token_verifier=? AND connection_id=?",
            params![verifier(code).as_slice(), connection],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match expires {
        None => "invitation_invalid_or_expired",
        Some(at) if at <= now => "invitation_expired",
        Some(_) => "invitation_for_another_account",
    })
}

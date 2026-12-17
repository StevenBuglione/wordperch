//! The installation's owner: claiming it, recovering it and the owner's sessions (Kotlin `install/Installation.kt`).

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::verifier;

use crate::{Result, secret_token, token_shaped};

/// The owner's session: short, because it can change the whole server.
pub const SESSION_SECONDS: i64 = 8 * 60 * 60;

/// How a claim or recovery attempt ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    /// The new owner session's token.
    Success(String),
    Invalid,
    Unavailable,
    RateLimited,
}

/// The owner's name, or `None` before the installation is claimed.
pub fn name(db: &Connection) -> Result<Option<String>> {
    Ok(db.query_row("SELECT owner FROM installation WHERE singleton=1", [], |row| row.get(0))?)
}

/// The owner's name when `token` is a live owner session.
pub fn for_session(db: &Connection, token: Option<&str>, now: i64) -> Result<Option<String>> {
    let Some(token) = token.filter(|t| token_shaped(t)) else {
        return Ok(None);
    };
    Ok(db
        .query_row(
            "SELECT owner FROM installation WHERE singleton=1 AND EXISTS(SELECT 1 FROM admin_session WHERE verifier=? AND expiry>?)",
            params![verifier(token).as_slice(), now],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

/// Claims the installation for `name`, or recovers it, with a code from `wordperch admin claim|recover`.
pub fn claim(db: &Transaction<'_>, token: &str, name: &str, now: i64) -> Result<Claim> {
    let claimed = self::name(db)?.is_some();
    let challenge = db
        .query_row(
            "SELECT verifier, expiry, attempts, recovery FROM bootstrap_challenge WHERE singleton=1",
            [],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((stored, expiry, attempts, _)) = challenge.filter(|c| c.3 == claimed) else {
        return Ok(if claimed { Claim::Unavailable } else { Claim::Invalid });
    };
    if expiry <= now {
        return Ok(Claim::Invalid);
    }
    if attempts >= 10 {
        return Ok(Claim::RateLimited);
    }
    if !wordperch_crypto::tokens::verifier_matches(token, &stored) {
        db.execute(
            "UPDATE bootstrap_challenge SET attempts=attempts+1 WHERE singleton=1",
            [],
        )?;
        return Ok(Claim::Invalid);
    }
    if !claimed {
        let changed = db.execute(
            "UPDATE installation SET owner=? WHERE singleton=1 AND owner IS NULL",
            [name],
        )?;
        if changed != 1 {
            return Err(crate::Error::Internal("Check failed."));
        }
    }
    db.execute("DELETE FROM bootstrap_challenge WHERE singleton=1", [])?;
    if claimed {
        db.execute("DELETE FROM admin_session", [])?;
    }
    let session = secret_token()?;
    db.execute(
        "INSERT INTO admin_session VALUES(?, ?)",
        params![verifier(&session).as_slice(), now + SESSION_SECONDS],
    )?;
    audit(
        db,
        if claimed {
            "recovery-completed"
        } else {
            "owner-established"
        },
        now,
    )?;
    Ok(Claim::Success(session))
}

fn audit(db: &Connection, action: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO installation_audit(action,occurred_at) VALUES(?,?)",
        params![action, now],
    )?;
    Ok(())
}

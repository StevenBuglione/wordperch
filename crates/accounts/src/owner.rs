mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;

use crate::{Result, secret_token, token_shaped};
pub use wordperch_accounts_api::owner::{Claim, REMEMBERED_SESSION_SECONDS, SESSION_SECONDS, Stay};

pub fn name(db: &Connection) -> Result<Option<String>> {
    Ok(db.query_row_cached("SELECT owner FROM installation WHERE singleton=1", [], |row| row.get(0))?)
}

pub fn for_session(db: &Connection, token: Option<&str>, now: i64) -> Result<Option<String>> {
    let Some(token) = token.filter(|t| token_shaped(t)) else {
        return Ok(None);
    };
    Ok(db
        .query_row_cached(
            "SELECT owner FROM installation WHERE singleton=1
               AND EXISTS(SELECT 1 FROM admin_session WHERE verifier=?1 AND expiry>?2)
               AND NOT EXISTS(SELECT 1 FROM admin_session_device d LEFT JOIN reader_session s ON s.verifier=d.device
                 WHERE d.verifier=?1 AND (s.expiry IS NULL OR s.expiry<=?2))",
            params![verifier(token).as_slice(), now],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

pub const CODE_SECONDS: i64 = 15 * 60;
pub const CODE_ATTEMPTS: i64 = 10;

pub fn issue(db: &Transaction<'_>, recovery: bool, now: i64) -> Result<String> {
    let claimed = name(db)?.is_some();
    if claimed != recovery {
        return Err(crate::Error::Internal(if claimed {
            "An owner already exists. Use admin recover."
        } else {
            "This installation has no owner. Use admin claim."
        }));
    }
    let token = secret_token()?;
    db.execute(
        "INSERT INTO bootstrap_challenge VALUES(1, ?, ?, 0, ?) \
         ON CONFLICT(singleton) DO UPDATE SET verifier=excluded.verifier, expiry=excluded.expiry, \
         recovery=excluded.recovery, attempts=0",
        params![verifier(&token).as_slice(), now + CODE_SECONDS, recovery],
    )?;
    audit(db, if recovery { "recovery-issued" } else { "claim-issued" }, now)?;
    Ok(token)
}

pub fn code_until(db: &Connection, now: i64) -> Result<Option<i64>> {
    Ok(db
        .query_row_cached(
            "SELECT expiry FROM bootstrap_challenge WHERE singleton=1 AND recovery=0 AND expiry>? AND attempts<?",
            params![now, CODE_ATTEMPTS],
            |row| row.get(0),
        )
        .optional()?)
}

#[derive(PartialEq, Eq)]
pub enum FirstStart {
    Owned,
    CodeWaiting,
    Issued(String),
}

impl std::fmt::Debug for FirstStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Owned => "Owned",
            Self::CodeWaiting => "CodeWaiting",
            Self::Issued(_) => "Issued",
        })
    }
}

pub fn first_start(db: &Transaction<'_>, now: i64) -> Result<FirstStart> {
    if name(db)?.is_some() {
        return Ok(FirstStart::Owned);
    }
    if code_until(db, now)?.is_some() {
        return Ok(FirstStart::CodeWaiting);
    }
    issue(db, false, now).map(FirstStart::Issued)
}

pub fn claim(db: &Transaction<'_>, token: &str, name: &str, stay: Stay, now: i64) -> Result<Claim> {
    let claimed = self::name(db)?.is_some();
    let challenge = db
        .query_row_cached(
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
    if attempts >= CODE_ATTEMPTS {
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
        db.execute("DELETE FROM admin_account", [])?;
        db.execute("DELETE FROM account_invitation", [])?;
        crate::admin_trust::withdraw(db)?;
    }
    let session = secret_token()?;
    db.execute(
        "INSERT INTO admin_session VALUES(?, ?)",
        params![verifier(&session).as_slice(), now + stay.seconds()],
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

pub(crate) fn audit(db: &Connection, action: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO installation_audit(action,occurred_at) VALUES(?,?)",
        params![action, now],
    )?;
    Ok(())
}

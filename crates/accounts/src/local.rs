mod enrollment;
mod service;
pub(crate) mod ways;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::{password, tokens::verifier};
use wordperch_store::CachedReads as _;
use wordperch_store::Store;

pub(crate) use enrollment::Prepared;
pub use enrollment::{enroll, finish, invite};

use crate::reader::{self, Grant};
use crate::{Error, Result, devices, provider_sessions, secret_token, token_shaped};
use enrollment::{encode, handle};

const INVALID: &str = "invalid_account_credentials";
const SIGN_IN: Error = Error::Failure("sign_in_required");

pub(crate) fn adopt(tx: &Transaction<'_>, session: &[u8; 32], now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO account_session(verifier) VALUES(?) ON CONFLICT DO NOTHING",
        [session.as_slice()],
    )?;
    tx.execute(
        "UPDATE reader_session SET expiry=max(expiry,?) WHERE verifier=?",
        params![now + reader::SESSION_SECONDS, session.as_slice()],
    )?;
    Ok(())
}

fn end_earlier(tx: &Transaction<'_>, principal: &str) -> Result<()> {
    provider_sessions::let_go(tx, principal)?;
    tx.execute(
        "DELETE FROM reader_session WHERE reader_id=? AND verifier NOT IN (SELECT verifier FROM account_session)",
        [principal],
    )?;
    Ok(())
}

pub fn end_replaced_sessions(tx: &Transaction<'_>) -> Result<usize> {
    let ended = tx.execute(
        "DELETE FROM reader_session WHERE reader_id IN (SELECT principal_id FROM reader_account)
         AND verifier NOT IN (SELECT verifier FROM account_session)",
        [],
    )?;
    let opened = tx.execute(
        "DELETE FROM admin_session WHERE verifier IN
         (SELECT owner_session FROM oidc_sign_in WHERE owner_session IS NOT NULL)",
        [],
    )?;
    Ok(ended + opened)
}

pub(crate) fn open_session(tx: &Transaction<'_>, principal: &str, now: i64) -> Result<String> {
    tx.execute("DELETE FROM reader_session WHERE expiry<=?", [now])?;
    let token = secret_token()?;
    let digest = verifier(&token);
    tx.execute(
        "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,?,?)",
        params![digest.as_slice(), principal, now + reader::SESSION_SECONDS],
    )?;
    tx.execute("INSERT INTO account_session(verifier) VALUES(?)", [digest.as_slice()])?;
    Ok(token)
}

pub fn login(store: &Store, username: &str, password: &str, now: i64) -> Result<String> {
    if password.len() > 1024 || username.len() > 256 {
        return Err(Error::Failure(INVALID));
    }
    let username = username.trim();
    let encoded = store.read(|db| -> Result<Option<String>> {
        Ok(db
            .query_row_cached(
                "SELECT password_hash FROM reader_account WHERE username=?",
                [username],
                |r| r.get(0),
            )
            .optional()?)
    })?;
    if !password::matches(password, encoded.as_deref()) {
        return Err(Error::Failure(INVALID));
    }
    store.write(|tx| {
        let id: String = tx
            .query_row_cached(
                "SELECT principal_id FROM reader_account WHERE username=? AND password_hash=?",
                params![username, encoded],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Failure(INVALID))?;
        open_session(tx, &id, now)
    })
}

pub fn recover(store: &Store, username: &str, code: &str, password: &str, now: i64) -> Result<String> {
    if !token_shaped(code) {
        return Err(Error::Failure(INVALID));
    }
    let username = handle(username)?;
    let encoded = encode(username, password)?;
    let replacement = secret_token()?;
    store.write(|tx| {
        let id: String = tx
            .query_row_cached(
                "SELECT principal_id FROM reader_account WHERE username=? AND recovery_verifier=?",
                params![username, verifier(code).as_slice()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Failure(INVALID))?;
        let renewed = ways::Renewed {
            password: &encoded,
            recovery_code: &replacement,
        };
        ways::renew(tx, &id, &renewed, now)?;
        Ok(replacement)
    })
}

pub fn resettable(db: &Connection, username: Option<&str>) -> Result<Option<String>> {
    if let Some(username) = username {
        return Ok(db
            .query_row_cached(
                "SELECT username FROM reader_account WHERE username=?",
                [username.trim()],
                |r| r.get(0),
            )
            .optional()?);
    }
    Ok(db
        .query_row_cached(
            "SELECT username FROM reader_account
             WHERE (principal_id IN (SELECT principal_id FROM admin_account) AND (SELECT COUNT(*) FROM admin_account)=1)
                OR (NOT EXISTS(SELECT 1 FROM admin_account) AND (SELECT COUNT(*) FROM reader_account)=1)",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn replace_password(store: &Store, username: &str, password: &str, now: i64) -> Result<String> {
    let encoded = encode(username, password)?;
    let replacement = secret_token()?;
    store.write(|tx| {
        let changed = tx.execute(
            "UPDATE reader_account SET password_hash=?,recovery_verifier=?,changed_at=? WHERE username=?",
            params![encoded, verifier(&replacement).as_slice(), now, username],
        )?;
        if changed != 1 {
            return Err(Error::Failure(INVALID));
        }
        crate::owner::audit(tx, "account-password-replaced", now)?;
        Ok(replacement)
    })
}

fn terminate(tx: &Transaction<'_>, id: &str) -> Result<()> {
    tx.execute("DELETE FROM reader_session WHERE reader_id=?", [id])?;
    tx.execute("DELETE FROM display_pairing WHERE principal_id=?", [id])?;
    tx.execute("DELETE FROM display_device WHERE principal_id=?", [id])?;
    Ok(())
}

pub fn revoke(tx: &Transaction<'_>, token: &str, now: i64) -> Result<String> {
    if !token_shaped(token) {
        return Err(SIGN_IN);
    }
    let grant = profile(tx, Some(token), now)?;
    devices::end_others(tx, &grant.id, &grant.digest, now)?;
    terminate(tx, &grant.id)?;
    Ok(grant.id)
}

pub(crate) const LIVE: &str = "(s.verifier IN (SELECT verifier FROM account_session)
     OR s.reader_id NOT IN (SELECT principal_id FROM reader_account))";

pub(crate) fn by_digest(db: &Connection, digest: [u8; 32], now: i64) -> Result<Option<Grant>> {
    Ok(db
        .query_row_cached(
            &format!(
                "SELECT r.id,r.name,s.expiry < ? AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=s.verifier),
                    r.key_ciphertext
                 FROM reader_session s JOIN library_reader r ON r.id=s.reader_id
                 WHERE s.verifier=? AND s.expiry>? AND {LIVE}"
            ),
            params![now + reader::SESSION_SECONDS - 86_400, digest.as_slice(), now],
            |r| {
                Ok(Grant {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    digest,
                    renew: r.get(2)?,
                    fence: reader::column_bytes(r.get_ref(3)?),
                    display: false,
                    key: false,
                    key_libraries: None,
                })
            },
        )
        .optional()?)
}

pub fn profile(db: &Connection, token: Option<&str>, now: i64) -> Result<Grant> {
    if let Some(session) = token.filter(|t| token_shaped(t)) {
        return by_digest(db, verifier(session), now)?.ok_or(SIGN_IN);
    }
    let connection = reader::active_connection(db)?.ok_or(SIGN_IN)?;
    reader::grant(db, token, &connection, now)
}

pub(crate) fn username(db: &Connection, reader: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT username FROM reader_account WHERE principal_id=?",
            [reader],
            |row| row.get(0),
        )
        .optional()?)
}

pub(crate) fn enrolled(db: &Connection, reader: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_account WHERE principal_id=?)",
        [reader],
        |r| r.get(0),
    )?)
}

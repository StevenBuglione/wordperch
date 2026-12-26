mod enrollment;
mod new_password;
mod service;
pub(crate) mod ways;

use std::sync::LazyLock;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::{password, tokens::verifier};
use wordperch_store::CachedReads as _;
use wordperch_store::Store;

pub(crate) use enrollment::Prepared;
pub use enrollment::{enroll, finish, invite};
pub use new_password::{choose_password, replace_password, resettable};

use crate::reader::{self, Grant};
use crate::{Error, Result, devices, provider_sessions, secret_token, token_shaped};
use enrollment::{encode, handle};
use new_password::{Replacement, SignedIn};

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

fn keep_other_devices(tx: &Transaction<'_>, principal: &str) -> Result<()> {
    tx.execute(
        "DELETE FROM reader_session WHERE reader_id=? AND verifier NOT IN (SELECT verifier FROM account_session)
         AND verifier IN (SELECT s.reader_session FROM oidc_sign_in s WHERE s.reader_session IS NOT NULL AND NOT EXISTS (
             SELECT 1 FROM oidc_sign_in here JOIN account_session a ON a.verifier=here.reader_session
             WHERE here.issuer=s.issuer AND here.subject=s.subject))",
        [principal],
    )?;
    provider_sessions::let_go(tx, principal)?;
    tx.execute(
        "INSERT INTO account_session(verifier) SELECT verifier FROM reader_session
         WHERE reader_id=? AND verifier NOT IN (SELECT verifier FROM account_session)",
        [principal],
    )?;
    Ok(())
}

pub fn keep_earlier_sessions(tx: &Transaction<'_>) -> Result<usize> {
    tx.execute(
        "DELETE FROM admin_session WHERE verifier IN
         (SELECT owner_session FROM oidc_sign_in WHERE owner_session IS NOT NULL)",
        [],
    )?;
    Ok(tx.execute(
        "INSERT INTO account_session(verifier) SELECT verifier FROM reader_session
         WHERE reader_id IN (SELECT principal_id FROM reader_account)
         AND verifier NOT IN (SELECT verifier FROM account_session)",
        [],
    )?)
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
        Replacement {
            password: &encoded,
            recovery_code: &replacement,
        }
        .save(tx, &id, SignedIn::Nowhere, now)?;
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

static SESSION: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT r.id,r.name,s.expiry < ? AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=s.verifier),
            r.key_ciphertext,
            (SELECT a.connection_id FROM library_active_source a WHERE a.connection_id=r.connection_id AND r.active=1)
         FROM reader_session s JOIN library_reader r ON r.id=s.reader_id
         WHERE s.verifier=? AND s.expiry>? AND {LIVE}"
    )
});

pub(crate) fn by_digest(db: &Connection, digest: [u8; 32], now: i64) -> Result<Option<Grant>> {
    Ok(with_active_source(db, digest, now)?.map(|(grant, _)| grant))
}

pub(crate) fn with_active_source(
    db: &Connection,
    digest: [u8; 32],
    now: i64,
) -> Result<Option<(Grant, Option<String>)>> {
    Ok(db
        .query_row_cached(
            &SESSION,
            params![now + reader::SESSION_SECONDS - 86_400, digest.as_slice(), now],
            |r| {
                let grant = Grant {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    digest,
                    renew: r.get(2)?,
                    fence: reader::column_bytes(r.get_ref(3)?),
                    display: false,
                    key: false,
                    key_libraries: None,
                };
                Ok((grant, r.get(4)?))
            },
        )
        .optional()?)
}

pub fn profile(db: &Connection, token: Option<&str>, now: i64) -> Result<Grant> {
    if let Some(session) = token.filter(|t| token_shaped(t)) {
        return by_digest(db, verifier(session), now)?.ok_or(SIGN_IN);
    }
    match token.filter(|t| crate::keys::token_shaped(t)) {
        Some(key) => reader::key_grant(db, key, now),
        None => Err(SIGN_IN),
    }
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

pub fn unnamed(db: &Connection) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_reader WHERE active=1 AND id NOT IN (SELECT principal_id FROM reader_account))",
        [],
        |r| r.get(0),
    )?)
}

pub(crate) fn enrolled(db: &Connection, reader: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_account WHERE principal_id=?)",
        [reader],
        |r| r.get(0),
    )?)
}

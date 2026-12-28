mod service;
#[cfg(test)]
mod tests;

use std::sync::LazyLock;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;
use wordperch_store::Store;

use crate::{Error, Result, token_shaped};

pub const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;
pub fn active_connection(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT connection_id FROM library_active_source WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn grant(db: &Connection, token: Option<&str>, connection: &str, now: i64) -> Result<Grant> {
    if let Some(key) = token.filter(|t| crate::keys::token_shaped(t)) {
        let grant = key_grant(db, key, now)?;
        return require_current(db, &grant, connection, now).map(|()| grant);
    }
    let Some(token) = token.filter(|t| token_shaped(t)) else {
        return Err(Error::Failure("sign_in_required"));
    };
    for_digest(db, &verifier(token), connection, now)
}

static IN_CONNECTION: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT r.id, r.name, s.expiry < ? AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=s.verifier), r.key_ciphertext
         FROM library_reader r JOIN reader_session s ON s.reader_id=r.id
         JOIN library_active_source a ON a.connection_id=r.connection_id
         WHERE s.verifier=? AND s.expiry>? AND r.active=1 AND a.connection_id=? AND {}",
        crate::local::LIVE
    )
});

static STILL_CURRENT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
         JOIN reader_session s ON s.reader_id=r.id
         WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=? AND s.verifier=? AND s.expiry>?
         AND {}",
        crate::local::LIVE
    )
});

static PRINCIPAL: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT s.reader_id FROM reader_session s WHERE s.verifier=? AND s.expiry>? AND {}",
        crate::local::LIVE
    )
});

pub fn for_digest(db: &Connection, digest: &[u8], connection: &str, now: i64) -> Result<Grant> {
    let Ok(digest) = <[u8; 32]>::try_from(digest) else {
        return Err(Error::Failure("sign_in_required"));
    };
    if connection == NATIVE || connection.starts_with("member-") {
        let grant = crate::local::by_digest(db, digest, now)?.ok_or(Error::Failure("sign_in_required"))?;
        require_current(db, &grant, connection, now)?;
        return Ok(grant);
    }
    if let Some(grant) = in_connection(db, digest, connection, now)? {
        return Ok(grant);
    }
    at_one_moment(db, |db| {
        let grant = crate::local::by_digest(db, digest, now)?.ok_or(Error::Failure("sign_in_required"))?;
        require_current(db, &grant, connection, now)?;
        Ok(grant)
    })
}

fn in_connection(db: &Connection, digest: [u8; 32], connection: &str, now: i64) -> Result<Option<Grant>> {
    Ok(db
        .query_row_cached(
            &IN_CONNECTION,
            params![now + SESSION_SECONDS - 86_400, digest.as_slice(), now, connection],
            |row| {
                Ok(Grant {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    digest,
                    renew: row.get(2)?,
                    fence: column_bytes(row.get_ref(3)?),
                    display: false,
                    key: false,
                    key_libraries: None,
                })
            },
        )
        .optional()?)
}

pub(crate) fn key_grant(db: &Connection, token: &str, now: i64) -> Result<Grant> {
    let access = crate::keys::authenticate(db, token, now, false)?;
    let Some(crate::keys::Access {
        principal: Some(principal),
        libraries,
        ..
    }) = access
    else {
        return Err(Error::Failure("sign_in_required"));
    };
    db.query_row_cached(
        "SELECT id, name, key_ciphertext FROM library_reader WHERE id=?",
        [&principal],
        |row| {
            Ok(Grant {
                id: row.get(0)?,
                name: row.get(1)?,
                digest: [0; 32],
                fence: column_bytes(row.get_ref(2)?),
                renew: false,
                display: false,
                key: true,
                key_libraries: libraries.clone(),
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

pub use wordperch_accounts_api::reader::{COOKIE_SECONDS, Grant, Profile};
pub use wordperch_store::column_bytes;

pub fn display_grant(db: &Connection, token: Option<&str>, connection: &str, now: i64) -> Result<Grant> {
    let Some(token) = token.filter(|t| token_shaped(t)) else {
        return Err(Error::Failure("sign_in_required"));
    };
    let digest = verifier(token);
    db.query_row_cached(
        "SELECT r.id, r.name, r.key_ciphertext FROM display_device d
         JOIN library_reader r ON r.id = d.principal_id
         JOIN library_active_source a ON a.connection_id = r.connection_id
         WHERE d.verifier = ? AND d.expires_at > ? AND r.active = 1 AND a.connection_id = ?",
        params![digest.as_slice(), now, connection],
        |row| {
            Ok(Grant {
                id: row.get(0)?,
                name: row.get(1)?,
                digest,
                fence: column_bytes(row.get_ref(2)?),
                renew: false,
                display: true,
                key: false,
                key_libraries: None,
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

pub(crate) const NATIVE: &str = "native-folders";

pub(crate) fn native_access(db: &Connection, principal: &str) -> Result<bool> {
    if !crate::local::enrolled(db, principal)? {
        return Ok(false);
    }
    let own: bool = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM added_library WHERE owner_id=?)",
        [principal],
        |r| r.get(0),
    )?;
    if own {
        return Ok(true);
    }
    let sections = db
        .prepare_cached(
            "SELECT connection_id FROM library_member WHERE enabled=1 AND provider IN ('managed','folder','added')",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(!crate::upstream::allowed_sections(db, principal, &sections)?.is_empty())
}

fn native_current(db: &Connection, g: &Grant, now: i64) -> Result<bool> {
    Ok(personal(db, g, now)? && native_access(db, &g.id)?)
}

fn personal(db: &Connection, g: &Grant, now: i64) -> Result<bool> {
    if !crate::local::enrolled(db, &g.id)? {
        return Ok(false);
    }
    if g.key {
        return Ok(db.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM library_reader WHERE id=? AND key_ciphertext=?)",
            params![g.id, g.fence],
            |row| row.get(0),
        )?);
    }
    let live = if g.display {
        "SELECT 1 FROM display_device d JOIN library_reader r ON r.id=d.principal_id WHERE r.id=? AND r.key_ciphertext=? AND d.verifier=? AND d.expires_at>?"
    } else {
        "SELECT 1 FROM reader_session s JOIN account_session a USING(verifier) JOIN library_reader r ON r.id=s.reader_id WHERE r.id=? AND r.key_ciphertext=? AND s.verifier=? AND s.expiry>?"
    };
    Ok(db
        .query_row_cached(live, params![g.id, g.fence, g.digest.as_slice(), now], |_| Ok(()))
        .optional()?
        .is_some())
}

fn paired(db: &Connection, token: Option<&str>, now: i64) -> Result<Grant> {
    let raw = token
        .filter(|s| token_shaped(s))
        .ok_or(Error::Failure("sign_in_required"))?;
    let digest = verifier(raw);
    db.query_row_cached("SELECT r.id,r.name,r.key_ciphertext FROM display_device d JOIN library_reader r ON r.id=d.principal_id WHERE d.verifier=? AND d.expires_at>?",
        params![digest.as_slice(),now],|row|Ok(Grant{id:row.get(0)?,name:row.get(1)?,digest,fence:column_bytes(row.get_ref(2)?),renew:false,display:true,key:false,key_libraries:None}))
        .optional()?.ok_or(Error::Failure("sign_in_required"))
}

pub fn sources(db: &Connection, grant: &Grant, now: i64) -> Result<Vec<String>> {
    let mut result = Vec::new();
    if let Some(connection) = active_connection(db)?
        && still_current(db, grant, &connection, now)?
    {
        result.push(connection);
    }
    if personal(db, grant, now)? {
        if native_access(db, &grant.id)? {
            result.push(NATIVE.to_owned());
        }
        result.extend(crate::upstream::members::linked_sources(db, &grant.id, now)?);
    }
    Ok(result)
}

pub fn source_for(db: &Connection, grant: &Grant, now: i64) -> Result<Option<String>> {
    if let Some(connection) = active_connection(db)?
        && still_current(db, grant, &connection, now)?
    {
        return Ok(Some(connection));
    }
    if !personal(db, grant, now)? {
        return Ok(None);
    }
    if native_access(db, &grant.id)? {
        return Ok(Some(NATIVE.to_owned()));
    }
    Ok(crate::upstream::members::linked_sources(db, &grant.id, now)?
        .into_iter()
        .next())
}

pub(crate) fn at_one_moment<T>(db: &Connection, look: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    if !db.is_autocommit() {
        return look(db);
    }
    let moment = db.unchecked_transaction()?;
    look(&moment)
}

fn first_source(db: &Connection, grant: &Grant, now: i64) -> Result<String> {
    if let Some(source) = source_for(db, grant, now)? {
        return Ok(source);
    }
    at_one_moment(db, |db| {
        let admitted = admitted_now(db, grant, now)?.ok_or(Error::Failure("sign_in_required"))?;
        if let Some(source) = source_for(db, &admitted, now)? {
            return Ok(source);
        }
        Err(Error::Failure(if personal(db, &admitted, now)? {
            "no_library"
        } else {
            "sign_in_required"
        }))
    })
}

pub fn still_current(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<bool> {
    if connection.starts_with("member-") {
        return Ok(personal(db, grant, now)?
            && crate::upstream::members::linked_sources(db, &grant.id, now)?
                .iter()
                .any(|s| s == connection));
    }
    if connection == NATIVE {
        return native_current(db, grant, now);
    }
    let found = if grant.key {
        db.query_row_cached(
            "SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
             WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=?",
            params![grant.id, grant.fence, connection],
            |_| Ok(()),
        )
    } else if grant.display {
        db.query_row_cached(
            "SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
             JOIN display_device d ON d.principal_id=r.id
             WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=? AND d.verifier=? AND d.expires_at>?",
            params![grant.id, grant.fence, connection, grant.digest.as_slice(), now],
            |_| Ok(()),
        )
    } else {
        db.query_row_cached(
            &STILL_CURRENT,
            params![grant.id, grant.fence, connection, grant.digest.as_slice(), now],
            |_| Ok(()),
        )
    };
    Ok(found.optional()?.is_some())
}

pub fn require_current(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<()> {
    if still_current(db, grant, connection, now)? {
        return Ok(());
    }
    at_one_moment(db, |db| current_or_why(db, grant, connection, now))
}

fn current_or_why(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<()> {
    if still_current(db, grant, connection, now)? {
        return Ok(());
    }
    let Some(admitted) = admitted_now(db, grant, now)? else {
        return Err(Error::Failure("sign_in_required"));
    };
    Err(Error::Failure(
        if crate::upstream::refused(db, &grant.id, connection)? {
            crate::upstream::KEY_REJECTED
        } else if still_current(db, &admitted, connection, now)? {
            crate::upstream::RELINKED
        } else if crate::local::enrolled(db, &grant.id)? {
            "no_library"
        } else {
            "sign_in_required"
        },
    ))
}

fn admitted_now(db: &Connection, grant: &Grant, now: i64) -> Result<Option<Grant>> {
    if !grant.key && !grant.display {
        return Ok(crate::local::by_digest(db, grant.digest, now)?.filter(|found| found.id == grant.id));
    }
    let fence = if grant.key {
        db.query_row_cached(
            "SELECT key_ciphertext FROM library_reader WHERE id=?",
            params![grant.id],
            |row| Ok(column_bytes(row.get_ref(0)?)),
        )
    } else {
        db.query_row_cached(
            "SELECT r.key_ciphertext FROM display_device d JOIN library_reader r ON r.id=d.principal_id
             WHERE r.id=? AND d.verifier=? AND d.expires_at>?",
            params![grant.id, grant.digest.as_slice(), now],
            |row| Ok(column_bytes(row.get_ref(0)?)),
        )
    }
    .optional()?;
    Ok(fence.map(|fence| Grant { fence, ..grant.clone() }))
}

pub fn signed_in(store: &Store, token: Option<&str>, display: bool, now: i64) -> Result<Grant> {
    reading(store, token, display, now, |_, _, _| Ok(())).map(|(grant, ())| grant)
}

fn admission(db: &Connection, token: Option<&str>, display: bool, now: i64) -> Result<(Grant, String)> {
    let (grant, active) = if display {
        (paired(db, token, now)?, None)
    } else if let Some(session) = token.filter(|t| token_shaped(t)) {
        crate::local::with_active_source(db, verifier(session), now)?.ok_or(Error::Failure("sign_in_required"))?
    } else {
        (crate::local::profile(db, token, now)?, None)
    };
    let source = match active.filter(|source| source != NATIVE && !source.starts_with("member-")) {
        Some(source) => source,
        None => first_source(db, &grant, now)?,
    };
    Ok((grant, source))
}

pub fn reading<T>(
    store: &Store,
    token: Option<&str>,
    display: bool,
    now: i64,
    block: impl FnOnce(&Connection, &Grant, String) -> Result<T>,
) -> Result<(Grant, T)> {
    let (grant, found) = store.read(|db| {
        let (grant, source) = admission(db, token, display, now)?;
        let found = block(db, &grant, source);
        Ok::<_, Error>((grant, found))
    })?;
    if grant.renew {
        store.write(|tx| renew(tx, &grant.digest, now))?;
    }
    found.map(|found| (grant, found))
}

pub fn account<T>(
    store: &Store,
    grant: &Grant,
    write: bool,
    now: i64,
    block: impl FnOnce(&Connection) -> Result<T>,
) -> Result<T> {
    let current = |db: &Connection| first_source(db, grant, now).map(drop);
    if write {
        store.write(|tx| {
            current(tx)?;
            block(tx)
        })
    } else {
        store.read(|db| {
            current(db)?;
            block(db)
        })
    }
}

pub fn renew(db: &Transaction<'_>, digest: &[u8; 32], now: i64) -> Result<bool> {
    Ok(db.execute(
        "UPDATE reader_session SET expiry=? WHERE verifier=? AND expiry>? AND expiry<?
            AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=reader_session.verifier)",
        params![
            now + SESSION_SECONDS,
            digest.as_slice(),
            now,
            now + SESSION_SECONDS - 86_400
        ],
    )? == 1)
}

pub fn sign_out(db: &Transaction<'_>, token: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "DELETE FROM reader_session WHERE verifier=? RETURNING reader_id",
            [verifier(token).as_slice()],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn require_active(db: &Connection, connection: &str) -> Result<()> {
    let active = db
        .query_row_cached(
            "SELECT 1 FROM library_active_source WHERE singleton=1 AND connection_id=?",
            [connection],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if active {
        Ok(())
    } else {
        Err(Error::Failure("source_changed"))
    }
}

pub fn active_name(db: &Connection, reader: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT name FROM library_reader WHERE id=? AND active=1",
            [reader],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn still_a_reader(db: &Connection, reader: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_reader r WHERE r.id=?
         AND (r.active=1 OR r.id IN (SELECT principal_id FROM reader_account)))",
        [reader],
        |row| row.get(0),
    )?)
}

pub fn current_readers(db: &Connection) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT id FROM library_reader
             WHERE (active=1 AND connection_id=(SELECT connection_id FROM library_active_source WHERE singleton=1))
                OR id IN (SELECT principal_id FROM reader_account)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn installed(db: &Connection) -> Result<bool> {
    Ok(db
        .query_row_cached("SELECT 1 FROM installation WHERE singleton=1", [], |_| Ok(()))
        .optional()?
        .is_some())
}

pub fn session_principal(db: &Connection, verifier: &[u8], now: i64) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(&PRINCIPAL, params![verifier, now], |r| r.get(0))
        .optional()?)
}

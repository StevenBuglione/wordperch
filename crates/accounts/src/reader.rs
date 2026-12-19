mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::verifier;
use wordperch_store::Store;

use crate::{Error, Result, token_shaped};

pub const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;
pub fn active_connection(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT connection_id FROM library_active_source WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn grant(db: &Connection, token: Option<&str>, connection: &str, now: i64) -> Result<Grant> {
    if let Some(key) = token.filter(|t| crate::keys::token_shaped(t)) {
        return key_grant(db, key, connection, now);
    }
    let Some(token) = token.filter(|t| token_shaped(t)) else {
        return Err(Error::Failure("sign_in_required"));
    };
    for_digest(db, &verifier(token), connection, now)
}

pub fn for_digest(db: &Connection, digest: &[u8], connection: &str, now: i64) -> Result<Grant> {
    let Ok(digest) = <[u8; 32]>::try_from(digest) else {
        return Err(Error::Failure("sign_in_required"));
    };
    db.query_row(
        "SELECT r.id, r.name, s.expiry < ? AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=s.verifier), r.key_ciphertext
         FROM library_reader r JOIN reader_session s ON s.reader_id=r.id
         JOIN library_active_source a ON a.connection_id=r.connection_id
         WHERE s.verifier=? AND s.expiry>? AND r.active=1 AND a.connection_id=?",
        params![now + SESSION_SECONDS - 86_400, digest.as_slice(), now, connection],
        |row| Ok(Grant { id: row.get(0)?, name: row.get(1)?, digest, renew: row.get(2)?, fence: column_bytes(row.get_ref(3)?), display: false, key: false, key_libraries: None }),
    )
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

fn key_grant(db: &Connection, token: &str, connection: &str, now: i64) -> Result<Grant> {
    let access = crate::keys::authenticate(db, token, Some(connection), now, false)?;
    let Some(crate::keys::Access {
        principal: Some(principal),
        libraries,
        ..
    }) = access
    else {
        return Err(Error::Failure("sign_in_required"));
    };
    db.query_row(
        "SELECT r.id, r.name, r.key_ciphertext FROM library_reader r
         JOIN library_active_source a ON a.connection_id=r.connection_id
         WHERE r.id=? AND r.active=1 AND a.connection_id=?",
        params![principal, connection],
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
    db.query_row(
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

pub fn still_current(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<bool> {
    let reader = "SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
                  WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=?";
    let found = if grant.key {
        db.query_row(reader, params![grant.id, grant.fence, connection], |_| Ok(()))
    } else {
        let live = if grant.display {
            "EXISTS(SELECT 1 FROM display_device d WHERE d.principal_id=r.id AND d.verifier=? AND d.expires_at>?)"
        } else {
            "EXISTS(SELECT 1 FROM reader_session s WHERE s.reader_id=r.id AND s.verifier=? AND s.expiry>?)"
        };
        db.query_row(
            &format!("{reader} AND {live}"),
            params![grant.id, grant.fence, connection, grant.digest.as_slice(), now],
            |_| Ok(()),
        )
    };
    Ok(found.optional()?.is_some())
}

pub fn signed_in(store: &Store, token: Option<&str>, display: bool, now: i64) -> Result<Grant> {
    let grant = store.read(|db| {
        let connection = active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
        if display {
            display_grant(db, token, &connection, now)
        } else {
            grant(db, token, &connection, now)
        }
    })?;
    if grant.renew {
        store.write(|tx| renew(tx, &grant.digest, now))?;
    }
    Ok(grant)
}

pub fn account<T>(
    store: &Store,
    grant: &Grant,
    write: bool,
    now: i64,
    block: impl FnOnce(&Connection) -> Result<T>,
) -> Result<T> {
    let current = |db: &Connection| -> Result<()> {
        let connection = active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
        if still_current(db, grant, &connection, now)? {
            Ok(())
        } else {
            Err(Error::Failure("sign_in_required"))
        }
    };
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
        .query_row(
            "DELETE FROM reader_session WHERE verifier=? RETURNING reader_id",
            [verifier(token).as_slice()],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn require_active(db: &Connection, connection: &str) -> Result<()> {
    let active = db
        .query_row(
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
        .query_row(
            "SELECT name FROM library_reader WHERE id=? AND active=1",
            [reader],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn active_on(db: &Connection, connection: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT id FROM library_reader WHERE active=1 AND connection_id=?")?
        .query_map([connection], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn installed(db: &Connection) -> Result<bool> {
    Ok(db
        .query_row("SELECT 1 FROM installation WHERE singleton=1", [], |_| Ok(()))
        .optional()?
        .is_some())
}

pub fn session_principal(db: &Connection, verifier: &[u8], now: i64) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT reader_id FROM reader_session WHERE verifier=? AND expiry>?",
            params![verifier, now],
            |r| r.get(0),
        )
        .optional()?)
}

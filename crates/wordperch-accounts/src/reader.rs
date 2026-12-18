//! Readers' sessions: who a `wordperch-reader` cookie signs in, the sliding renewal and signing out (Kotlin
//! `library/Library.kt` `grant`, `renewReaderSession`, `signOut`).

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::Serialize;
use wordperch_crypto::tokens::verifier;
use wordperch_store::Store;

use crate::permissions::ReaderPermissions;
use crate::{Error, Result, token_shaped};

/// A reader's session ends this long after it was last used, renewed at most once a day.
pub const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;
/// The reader cookie's own lifetime: the browser's limit. The server's session end is what counts.
pub const COOKIE_SECONDS: i64 = 400 * 24 * 60 * 60;

/// The library connection readers sign in to, as Kotlin's loaded library knows it.
pub fn active_connection(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT connection_id FROM library_active_source WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

/// The reader a session cookie signs in.
#[derive(Debug, Clone)]
pub struct Grant {
    pub id: String,
    pub name: String,
    /// The session's verifier, for renewing it.
    pub digest: [u8; 32],
    /// The reader's sealed key or link generation when the session was read: a change means the reader was
    /// signed in again elsewhere, and work started on the old grant stops (Kotlin's `stillCurrent`).
    pub fence: Vec<u8>,
    /// Whether this use should move the session's end along.
    pub renew: bool,
    /// A paired TV's grant: `digest` is the TV's verifier, and the grant is never renewed.
    pub display: bool,
    /// A reader's script key (`wpk_…`) acting as its reader (Kotlin's `keyGrant`): there is no session, `digest`
    /// is empty, and the grant is never renewed.
    pub key: bool,
    /// The libraries a key grant is limited to (`keyLibraries`); `None` for all the reader's, and for any other grant.
    pub key_libraries: Option<Vec<String>>,
}

impl Grant {
    /// Kotlin's `grant.session` (`checkNotNull(sessionVerifier)`): the session's verifier, which a key grant
    /// doesn't have, so a route that needs it answers 500, as Kotlin's did.
    ///
    /// # Errors
    ///
    /// A key grant: Kotlin's `IllegalStateException`, answered 500 with its message.
    pub fn session(&self) -> Result<[u8; 32]> {
        if self.key {
            Err(Error::Internal("Required value was null."))
        } else {
            Ok(self.digest)
        }
    }
}

/// The reader for `token` in `connection` (Kotlin `grant`): a reader's script key (`wpk_…`) acts as its reader
/// ([`key_grant`]), anything else must be a live session.
pub fn grant(db: &Connection, token: Option<&str>, connection: &str, now: i64) -> Result<Grant> {
    if let Some(key) = token.filter(|t| crate::keys::token_shaped(t)) {
        return key_grant(db, key, connection, now);
    }
    let Some(token) = token.filter(|t| token_shaped(t)) else {
        return Err(Error::Failure("sign_in_required"));
    };
    for_digest(db, &verifier(token), connection, now)
}

/// The reader whose session has the verifier `digest` (Kotlin `grantForDigest`): a TV reads its word through the
/// session of the phone that put it there.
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

/// Kotlin's `keyGrant`: a live reader's key (checked without touching its last use, and never logged) acts as its
/// reader the way background work finds them (`grantForSchedule`: active, in `connection`), limited to the key's
/// libraries. The owner's key, or one that isn't live, signs nobody in.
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

/// A column's bytes as JDBC's `getBytes` reads them: a blob's or text's bytes, nothing for NULL.
pub fn column_bytes(value: rusqlite::types::ValueRef<'_>) -> Vec<u8> {
    match value {
        rusqlite::types::ValueRef::Blob(b) | rusqlite::types::ValueRef::Text(b) => b.to_vec(),
        _ => Vec::new(),
    }
}

/// The reader a paired TV reads for (Kotlin `displayGrant`): the TV's session is live, its reader active and in
/// `connection`. A TV's session is never renewed.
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

/// Whether the reader of `grant` is still signed in the same way inside a write: still active, in the active
/// source, with the same key, and the session (or the paired TV) still live (Kotlin's `stillCurrent`). A key grant
/// has neither, so only the reader is checked.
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

/// Who a request acts for: the reader a session cookie signs in, renewing the session when it's due (Kotlin
/// `grant`, through `grantForDigest`), or with `display`, the reader a paired TV reads for (`displayGrant`, never
/// renewed). A reader's script key in the reader cookie acts as its reader ([`grant`]).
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

/// Runs `block` for the reader of `grant` once they are still signed in the same way, on a read connection or, with
/// `write`, inside one transaction (Kotlin `account(token, display, write)` after its grant).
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

/// Moves a used session's end to [`SESSION_SECONDS`] from now, with Kotlin's conditions. Returns whether it did.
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

/// Ends a reader session. Returns the reader it belonged to.
pub fn sign_out(db: &Transaction<'_>, token: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "DELETE FROM reader_session WHERE verifier=? RETURNING reader_id",
            [verifier(token).as_slice()],
            |row| row.get(0),
        )
        .optional()?)
}

/// `GET /api/v2/me` for a reader: `ReaderProfile` in Kotlin's field order.
#[derive(Debug, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub role: &'static str,
    pub permissions: ReaderPermissions,
}

/// Kotlin's `requireActiveSource`: the library the reader belongs to is still the active one.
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

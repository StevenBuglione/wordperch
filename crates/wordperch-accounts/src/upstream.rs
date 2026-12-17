//! What reaching Kotlin's library for a reader reads and writes (Kotlin `Library.withUpstream`, `keyOf`,
//! `grantForSchedule` and `stillCurrent`, with `CredentialVault.use` and `needsRelink`): the reader's key, the
//! Kavita account's creation time kept on first use, and a reader whose key Kavita refused signed out.
//!
//! The calls to Kavita between these steps are the caller's.

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_store::Store;
use zeroize::Zeroizing;

use crate::reader::column_bytes;
use crate::vault::{self, Slot};
use crate::{Error, Result};

/// How long a secret's last use is kept to (`CredentialVault.USE_RESOLUTION`).
const USE_RESOLUTION: i64 = 300;

/// A reader linked to the active library, as background work finds them (`grantForSchedule`): no session.
#[derive(Debug, Clone)]
pub struct Linked {
    pub id: String,
    pub upstream_id: String,
    pub name: String,
    /// The sealed key, or the vault link's generation when [`Self::in_vault`].
    pub fence: Vec<u8>,
    /// When the reader's Kavita account was created, once a request has read it.
    pub created: Option<String>,
    pub in_vault: bool,
}

/// The active reader `reader` of `connection`, or `sign_in_required` (`grantForSchedule`).
pub fn scheduled(db: &Connection, reader: &str, connection: &str) -> Result<Linked> {
    db.query_row(
        "SELECT r.id,r.upstream_id,r.name,r.key_ciphertext,r.upstream_created_utc,r.key_in_vault FROM library_reader r
         JOIN library_active_source a ON a.connection_id=r.connection_id
         WHERE r.id=? AND r.active=1 AND a.connection_id=?",
        params![reader, connection],
        |row| {
            Ok(Linked {
                id: row.get(0)?,
                upstream_id: row.get(1)?,
                name: row.get(2)?,
                fence: column_bytes(row.get_ref(3)?),
                created: row.get(4)?,
                in_vault: row.get::<_, i64>(5)? == 1,
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

/// `stillCurrent` for a grant with no session or paired TV: still active, in the active library, with the same key.
pub fn still_current(db: &Connection, linked: &Linked, connection: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
             WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=?",
            params![linked.id, linked.fence, connection],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Why a key can't be had: Kotlin's exception, as a failure reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFailure {
    /// A `ReaderFailure` with this reason.
    Reader(&'static str),
    /// The sealed key wouldn't open (`GeneralSecurityException`), or the database failed.
    Unexpected,
}

/// The reader's Kavita key (`keyOf`): sealed in their row, or in the vault, whose use is noted every few minutes.
pub fn key(
    store: &Store,
    aead: &Aead,
    linked: &Linked,
    connection: &str,
    now: i64,
) -> std::result::Result<Zeroizing<String>, KeyFailure> {
    if !linked.in_vault {
        let scope = format!("{connection}/{}/{}", linked.id, linked.upstream_id);
        let plain = aead
            .decrypt(&linked.fence, scope.as_bytes())
            .map_err(|_| KeyFailure::Unexpected)?;
        return Ok(Zeroizing::new(String::from_utf8_lossy(&plain).into_owned()));
    }
    let slot = vault::KAVITA;
    let read = store.read(|db| -> Result<_> {
        let Some(secret) = vault::peek(db, aead, &linked.id, slot, false, now)? else {
            return Ok(None);
        };
        let last: Option<Option<i64>> = db
            .query_row(
                "SELECT last_used_at FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?",
                params![linked.id, slot.kind, slot.provider],
                |row| row.get(0),
            )
            .optional()?;
        Ok(Some((secret, last.flatten())))
    });
    // Removed, refused or expired: the reader signs in with Kavita again.
    let (secret, last) = read
        .map_err(|_| KeyFailure::Unexpected)?
        .ok_or(KeyFailure::Reader("sign_in_required"))?;
    if last.is_none_or(|at| now - at >= USE_RESOLUTION) {
        store
            .write(|tx| -> Result<_> {
                tx.execute(
                    "UPDATE reader_credential SET last_used_at=? WHERE principal_id=? AND kind=? AND provider=?",
                    params![now, linked.id, slot.kind, slot.provider],
                )?;
                Ok(())
            })
            .map_err(|_| KeyFailure::Unexpected)?;
    }
    Ok(secret)
}

/// The reader a session or paired TV signs in, as reaching their library needs them (`grantForDigest` and
/// `displayGrant` read these with the grant); `fence` is the grant's.
pub fn of_grant(db: &Connection, grant: &crate::reader::Grant) -> Result<Linked> {
    db.query_row(
        "SELECT upstream_id, upstream_created_utc, key_in_vault FROM library_reader WHERE id=?",
        [&grant.id],
        |row| {
            Ok(Linked {
                id: grant.id.clone(),
                upstream_id: row.get(0)?,
                name: grant.name.clone(),
                fence: grant.fence.clone(),
                created: row.get(1)?,
                in_vault: row.get::<_, i64>(2)? == 1,
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

/// Keeps the Kavita account's creation time the first time it is read; `upstream_identity_changed` when another
/// account's is already kept, `sign_in_required` when the reader was signed out meanwhile.
pub fn keep_created(tx: &Transaction<'_>, linked: &Linked, connection: &str, created: &str) -> Result<()> {
    if !still_current(tx, linked, connection)? {
        return Err(Error::Failure("sign_in_required"));
    }
    keep(tx, linked, created)
}

/// [`keep_created`] for a reader's request: their session or paired TV must still be the one that asked.
pub fn keep_created_for(
    tx: &Transaction<'_>,
    grant: &crate::reader::Grant,
    linked: &Linked,
    connection: &str,
    created: &str,
    now: i64,
) -> Result<()> {
    if !crate::reader::still_current(tx, grant, connection, now)? {
        return Err(Error::Failure("sign_in_required"));
    }
    keep(tx, linked, created)
}

fn keep(tx: &Transaction<'_>, linked: &Linked, created: &str) -> Result<()> {
    let kept = tx.execute(
        "UPDATE library_reader SET upstream_created_utc=?
         WHERE id=? AND (upstream_created_utc IS NULL OR upstream_created_utc=?)",
        params![created, linked.id, created],
    )?;
    if kept == 1 {
        Ok(())
    } else {
        Err(Error::Failure("upstream_identity_changed"))
    }
}

/// Kavita refused the reader's key: unless they linked a newer one since, they are signed out everywhere and their
/// vault link waits for them to link again.
pub fn key_rejected(tx: &Transaction<'_>, linked: &Linked, now: i64) -> Result<()> {
    let suspended = tx.execute(
        "UPDATE library_reader SET active=0 WHERE id=? AND key_ciphertext=?",
        params![linked.id, linked.fence],
    )?;
    if suspended != 1 {
        return Ok(());
    }
    tx.execute("DELETE FROM reader_session WHERE reader_id=?", [&linked.id])?;
    let slot = vault::KAVITA;
    let handle: Option<String> = tx
        .query_row(
            "UPDATE reader_credential SET state='needs_relink',updated_at=? WHERE principal_id=? AND kind=? AND provider=? AND state='linked'
             RETURNING handle",
            params![now, linked.id, slot.kind, slot.provider],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(handle) = handle {
        audit(tx, &linked.id, &handle, slot, now)?;
    }
    Ok(())
}

fn audit(tx: &Transaction<'_>, principal: &str, handle: &str, slot: Slot, now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,'needs_relink','server',?)",
        params![principal, handle, slot.kind, slot.provider, now],
    )?;
    Ok(())
}

/// The reader's own libraries as the owner narrowed them, by the library's own ID (`permissions.narrow` and
/// `LibraryIds` for the active library): `sections` in Kavita's order, those the owner allows.
pub fn allowed_sections(db: &Connection, principal: &str, sections: &[String]) -> Result<Vec<String>> {
    let permissions = crate::permissions::read_stored(db, principal)?;
    Ok(sections
        .iter()
        .filter(|id| {
            permissions.libraries.as_ref().is_none_or(|allowed| {
                let qualified = if id.starts_with('@') {
                    format!("@/{id}")
                } else {
                    (*id).clone()
                };
                allowed.contains(&qualified)
            })
        })
        .cloned()
        .collect())
}

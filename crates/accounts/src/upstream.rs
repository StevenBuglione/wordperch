pub(crate) mod members;
mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_store::CachedReads as _;
use wordperch_store::Store;
use zeroize::Zeroizing;

use crate::reader::{self, Grant, NATIVE, active_connection, at_one_moment, column_bytes, native_access};
use crate::vault::{self, Slot};
pub(crate) const KEY_REJECTED: &str = "upstream_key_rejected";
pub(crate) const RELINKED: &str = "upstream_unavailable";

use crate::{Error, Result};
pub use wordperch_accounts_api::upstream::{KeyFailure, Linked};

const USE_RESOLUTION: i64 = 300;

pub fn sources_of(db: &Connection, reader: &str, now: i64) -> Result<Vec<String>> {
    let mut found = Vec::new();
    if let Some(connection) = active_connection(db)?
        && on_active_source(db, reader, &connection)?.is_some()
    {
        found.push(connection);
    }
    if native_access(db, reader)? {
        found.push(NATIVE.to_owned());
    }
    if crate::local::enrolled(db, reader)? {
        found.extend(members::linked_sources(db, reader, now)?);
    }
    Ok(found)
}

pub fn first_source_of(db: &Connection, reader: &str, now: i64) -> Result<String> {
    if let Some(source) = sources_of(db, reader, now)?.into_iter().next() {
        return Ok(source);
    }
    at_one_moment(db, |db| match sources_of(db, reader, now)?.into_iter().next() {
        Some(source) => Ok(source),
        None => Err(Error::Failure(without_library(db, reader, now)?)),
    })
}

pub(crate) fn without_library(db: &Connection, reader: &str, now: i64) -> Result<&'static str> {
    Ok(if !crate::local::enrolled(db, reader)? {
        "sign_in_required"
    } else if members::refused_links(db, reader, now)?.is_empty() {
        "no_library"
    } else {
        KEY_REJECTED
    })
}

pub fn scheduled(db: &Connection, reader: &str, connection: &str) -> Result<Linked> {
    if let Some(linked) = link(db, reader, connection)? {
        return Ok(linked);
    }
    at_one_moment(db, |db| match link(db, reader, connection)? {
        Some(linked) => Ok(linked),
        None => Err(Error::Failure(unlinked(db, reader, connection)?)),
    })
}

fn unlinked(db: &Connection, reader: &str, connection: &str) -> Result<&'static str> {
    Ok(if refused(db, reader, connection)? {
        KEY_REJECTED
    } else if crate::local::enrolled(db, reader)? {
        "no_library"
    } else {
        "sign_in_required"
    })
}

pub fn link_for(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<Linked> {
    if let Some(linked) = granted(db, grant, connection)? {
        return Ok(linked);
    }
    at_one_moment(db, |db| {
        if let Some(linked) = granted(db, grant, connection)? {
            return Ok(linked);
        }
        reader::require_current(db, grant, connection, now)?;
        Err(Error::Failure(RELINKED))
    })
}

fn granted(db: &Connection, grant: &Grant, connection: &str) -> Result<Option<Linked>> {
    if connection.starts_with("member-") {
        members::scheduled(db, &grant.id, connection)
    } else {
        with_fence(db, grant)
    }
}

fn link(db: &Connection, reader: &str, connection: &str) -> Result<Option<Linked>> {
    if connection.starts_with("member-") {
        members::scheduled(db, reader, connection)
    } else if connection == NATIVE {
        in_folders(db, reader)
    } else {
        on_active_source(db, reader, connection)
    }
}

fn in_folders(db: &Connection, reader: &str) -> Result<Option<Linked>> {
    if !native_access(db, reader)? {
        return Ok(None);
    }
    Ok(db
        .query_row_cached(
            "SELECT name,key_ciphertext FROM library_reader WHERE id=?",
            [reader],
            |row| {
                Ok(Linked {
                    id: reader.to_owned(),
                    upstream_id: reader.to_owned(),
                    name: row.get(0)?,
                    fence: column_bytes(row.get_ref(1)?),
                    created: None,
                    in_vault: false,
                })
            },
        )
        .optional()?)
}

fn on_active_source(db: &Connection, reader: &str, connection: &str) -> Result<Option<Linked>> {
    Ok(db.query_row_cached(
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
    .optional()?)
}

pub fn still_current(db: &Connection, linked: &Linked, connection: &str) -> Result<bool> {
    if connection.starts_with("member-") {
        return Ok(members::scheduled(db, &linked.id, connection)?.is_some_and(|l| l.fence == linked.fence));
    }
    if connection == NATIVE {
        return Ok(in_folders(db, &linked.id)?.is_some_and(|l| l.fence == linked.fence));
    }
    Ok(db
        .query_row_cached(
            "SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
             WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=?",
            params![linked.id, linked.fence, connection],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub fn require_current(db: &Connection, linked: &Linked, connection: &str) -> Result<()> {
    if still_current(db, linked, connection)? {
        return Ok(());
    }
    at_one_moment(db, |db| match link(db, &linked.id, connection)? {
        Some(now) if now.fence == linked.fence => Ok(()),
        Some(_) => Err(Error::Failure(RELINKED)),
        None => Err(Error::Failure(unlinked(db, &linked.id, connection)?)),
    })
}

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
    let slot = members::slot(connection);
    let read = store.read(|db| -> Result<_> {
        if connection.starts_with("member-") && !still_current(db, linked, connection)? {
            return Ok(None);
        }
        let Some(secret) = vault::peek(db, aead, &linked.id, slot, false, now)? else {
            return Ok(None);
        };
        let last: Option<Option<i64>> = db
            .query_row_cached(
                "SELECT last_used_at FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?",
                params![linked.id, slot.kind, slot.provider],
                |row| row.get(0),
            )
            .optional()?;
        Ok(Some((secret, last.flatten())))
    });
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

pub fn of_grant(db: &Connection, grant: &Grant) -> Result<Linked> {
    with_fence(db, grant)?.ok_or(Error::Failure("sign_in_required"))
}

fn with_fence(db: &Connection, grant: &Grant) -> Result<Option<Linked>> {
    Ok(db
        .query_row_cached(
            "SELECT upstream_id, upstream_created_utc, key_in_vault FROM library_reader
         WHERE id=? AND active=1 AND connection_id=(SELECT connection_id FROM library_active_source WHERE singleton=1)
         AND key_ciphertext=?",
            params![grant.id, grant.fence],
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
        .optional()?)
}

pub fn keep_created(tx: &Transaction<'_>, linked: &Linked, connection: &str, created: &str) -> Result<()> {
    require_current(tx, linked, connection)?;
    keep(tx, linked, created)
}

pub fn keep_created_for(
    tx: &Transaction<'_>,
    grant: &Grant,
    linked: &Linked,
    connection: &str,
    created: &str,
    now: i64,
) -> Result<()> {
    reader::require_current(tx, grant, connection, now)?;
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

pub fn key_rejected(tx: &Transaction<'_>, linked: &Linked, now: i64) -> Result<()> {
    let suspended = tx.execute(
        "UPDATE library_reader SET active=0 WHERE id=? AND key_ciphertext=?",
        params![linked.id, linked.fence],
    )?;
    if suspended != 1 {
        return Ok(());
    }
    let slot = vault::KAVITA;
    let handle: Option<String> = tx
        .query_row_cached(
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

pub(crate) fn refused(db: &Connection, reader: &str, connection: &str) -> Result<bool> {
    let refused = members::refused_links(db, reader, wordperch_store::now())?;
    Ok(refused.iter().any(|link| link == connection))
}

fn audit(tx: &Transaction<'_>, principal: &str, handle: &str, slot: Slot, now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,'needs_relink','server',?)",
        params![principal, handle, slot.kind, slot.provider, now],
    )?;
    Ok(())
}

pub fn allowed_sections(db: &Connection, principal: &str, sections: &[String]) -> Result<Vec<String>> {
    let libraries = crate::permissions::read_stored(db, principal)?.libraries;
    Ok(libraries.map_or_else(|| sections.to_vec(), |allowed| within(&allowed, sections)))
}

fn within(allowed: &[String], sections: &[String]) -> Vec<String> {
    sections
        .iter()
        .filter(|id| {
            if id.starts_with('@') {
                allowed.contains(&format!("@/{id}"))
            } else {
                allowed.contains(id)
            }
        })
        .cloned()
        .collect()
}

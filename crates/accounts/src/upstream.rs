pub(crate) mod members;
mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_store::CachedReads as _;
use wordperch_store::Store;
use zeroize::Zeroizing;

use crate::reader::column_bytes;
use crate::vault::{self, Slot};
use crate::{Error, Result};
pub use wordperch_accounts_api::upstream::{KeyFailure, Linked};

const USE_RESOLUTION: i64 = 300;

pub fn scheduled(db: &Connection, reader: &str, connection: &str) -> Result<Linked> {
    if connection.starts_with("member-") {
        return members::scheduled(db, reader, connection)?.ok_or(Error::Failure("sign_in_required"));
    }
    db.query_row_cached(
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

pub fn still_current(db: &Connection, linked: &Linked, connection: &str) -> Result<bool> {
    if connection.starts_with("member-") {
        return Ok(members::scheduled(db, &linked.id, connection)?.is_some_and(|l| l.fence == linked.fence));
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

pub fn of_grant(db: &Connection, grant: &crate::reader::Grant) -> Result<Linked> {
    db.query_row_cached(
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
    .optional()?
    .ok_or(Error::Failure("sign_in_required"))
}

pub fn keep_created(tx: &Transaction<'_>, linked: &Linked, connection: &str, created: &str) -> Result<()> {
    if !still_current(tx, linked, connection)? {
        return Err(Error::Failure("sign_in_required"));
    }
    keep(tx, linked, created)
}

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

pub fn key_rejected(tx: &Transaction<'_>, linked: &Linked, now: i64) -> Result<()> {
    let suspended = tx.execute(
        "UPDATE library_reader SET active=0 WHERE id=? AND key_ciphertext=?",
        params![linked.id, linked.fence],
    )?;
    if suspended != 1 {
        return Ok(());
    }
    tx.execute(
        "DELETE FROM reader_session WHERE verifier NOT IN (SELECT verifier FROM account_session) AND reader_id=?",
        [&linked.id],
    )?;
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

fn audit(tx: &Transaction<'_>, principal: &str, handle: &str, slot: Slot, now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,'needs_relink','server',?)",
        params![principal, handle, slot.kind, slot.provider, now],
    )?;
    Ok(())
}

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

mod service;

use rusqlite::{Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_store::CachedReads as _;

use crate::{Error, Result, local, reader, vault};
pub use wordperch_accounts_api::kavita::{Account, VerifiedLink};

pub fn same_account(linked: &crate::upstream::Linked, account: &Account<'_>) -> bool {
    linked.upstream_id == account.id && linked.created.as_deref().is_none_or(|c| c == account.created)
}

pub fn attach(
    tx: &Transaction<'_>,
    aead: &Aead,
    grant: &reader::Grant,
    link: VerifiedLink<'_>,
    now: i64,
) -> Result<()> {
    let VerifiedLink {
        connection,
        key,
        account,
    } = link;
    reader::require_active(tx, connection)?;
    if reader::still_current(tx, grant, connection, now)? {
        if !same_account(&crate::upstream::of_grant(tx, grant)?, &account) {
            return Err(Error::Failure("upstream_identity_changed"));
        }
    } else {
        let here = !grant.key
            && !grant.display
            && local::by_digest(tx, grant.digest, now)?.is_some_and(|signed_in| signed_in.id == grant.id);
        if !here {
            return Err(Error::Failure("sign_in_required"));
        }
        if used_by_another(tx, connection, &account, &grant.id)? {
            return Err(Error::Failure("library_account_in_use"));
        }
        let connected = tx.execute(
            "UPDATE library_reader SET connection_id=?1,upstream_id=?2,upstream_created_utc=?3,active=1
             WHERE id=?4 AND key_ciphertext=?5 AND
             (connection_id IS NULL OR connection_id<>?1
                OR (upstream_id=?2 AND (upstream_created_utc IS NULL OR upstream_created_utc=?3)))",
            params![connection, account.id, account.created, grant.id, grant.fence],
        )?;
        if connected != 1 {
            return Err(Error::Failure("upstream_identity_changed"));
        }
    }
    relink(tx, aead, grant, connection, key, now)
}

fn used_by_another(tx: &Transaction<'_>, connection: &str, account: &Account<'_>, reader: &str) -> Result<bool> {
    Ok(tx.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_reader WHERE connection_id=? AND upstream_id=? AND id<>?)",
        params![connection, account.id, reader],
        |row| row.get(0),
    )?)
}

pub fn relink(
    tx: &Transaction<'_>,
    aead: &Aead,
    grant: &reader::Grant,
    connection: &str,
    key: &str,
    now: i64,
) -> Result<()> {
    if !reader::still_current(tx, grant, connection, now)? {
        return Err(Error::Failure("sign_in_required"));
    }
    vault::link(tx, aead, &grant.id, vault::KAVITA, key, now)?;
    let mut generation = vec![0; 32];
    getrandom::fill(&mut generation).map_err(|e| Error::Random(e.to_string()))?;
    tx.execute(
        "UPDATE library_reader SET key_ciphertext=?,key_in_vault=1 WHERE id=?",
        params![generation, grant.id],
    )?;
    Ok(())
}

pub fn unlink(tx: &Transaction<'_>, principal: &str, handle: &str, now: i64) -> Result<()> {
    vault::remove(tx, principal, handle, now)?;
    tx.execute("UPDATE library_reader SET active=0 WHERE id=?", [principal])?;
    Ok(())
}

pub fn move_keys_into_vault(tx: &Transaction<'_>, aead: &Aead, now: i64) -> Result<usize> {
    let legacy = legacy_keys(tx)?;
    if legacy.is_empty() {
        return Ok(0);
    }
    tx.execute_batch("PRAGMA secure_delete=ON")?;
    let moved = move_each(tx, aead, &legacy, now);
    tx.execute_batch("PRAGMA secure_delete=OFF")?;
    moved
}

type Legacy = (String, String, String, Vec<u8>);

fn legacy_keys(tx: &Transaction<'_>) -> Result<Vec<Legacy>> {
    let mut query = tx.prepare_cached(
        "SELECT id,connection_id,upstream_id,key_ciphertext FROM library_reader WHERE key_in_vault=0",
    )?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            text_of(row.get_ref(2)?),
            reader::column_bytes(row.get_ref(3)?),
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn text_of(value: rusqlite::types::ValueRef<'_>) -> String {
    match value {
        rusqlite::types::ValueRef::Integer(n) => n.to_string(),
        rusqlite::types::ValueRef::Real(n) => n.to_string(),
        rusqlite::types::ValueRef::Text(b) | rusqlite::types::ValueRef::Blob(b) => {
            String::from_utf8_lossy(b).into_owned()
        }
        rusqlite::types::ValueRef::Null => "null".to_owned(),
    }
}

fn move_each(tx: &Transaction<'_>, aead: &Aead, legacy: &[Legacy], now: i64) -> Result<usize> {
    let mut moved = 0;
    for (id, connection, upstream, sealed) in legacy {
        let scope = wordperch_crypto::aad::kavita_key(connection, id, upstream);
        let Ok(opened) = aead.decrypt(sealed, &scope) else {
            continue;
        };
        let key = zeroize::Zeroizing::new(String::from_utf8_lossy(&opened).into_owned());
        vault::link_by_server(tx, aead, id, vault::KAVITA, &key, now)?;
        let mut generation = vec![0; 32];
        getrandom::fill(&mut generation).map_err(|e| Error::Random(e.to_string()))?;
        tx.execute(
            "UPDATE library_reader SET key_ciphertext=?,key_in_vault=1 WHERE id=?",
            params![generation, id],
        )?;
        moved += 1;
    }
    Ok(moved)
}

mod service;

use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;

use crate::{Error, Result, invitations, reader, vault};
pub use wordperch_accounts_api::kavita::{Account, Admission, VerifiedLink};

struct Existing {
    id: String,
    created: Option<String>,
    fence: Vec<u8>,
    in_vault: bool,
}

fn existing(tx: &Transaction<'_>, connection: &str, account: &Account<'_>) -> Result<Option<Existing>> {
    let previous = tx
        .query_row_cached(
            "SELECT id,upstream_created_utc,key_ciphertext,key_in_vault FROM library_reader WHERE connection_id=? AND upstream_id=?",
            params![connection, account.id],
            |row| {
                Ok(Existing {
                    id: row.get(0)?,
                    created: row.get(1)?,
                    fence: reader::column_bytes(row.get_ref(2)?),
                    in_vault: row.get::<_, i64>(3)? == 1,
                })
            },
        )
        .optional()?;
    if let Some(prior) = &previous
        && tx.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM reader_account WHERE principal_id=? AND legacy_sign_in=0)",
            [&prior.id],
            |row| row.get::<_, bool>(0),
        )?
    {
        return Err(Error::Failure("reader_admission_closed"));
    }
    Ok(previous)
}

pub fn sign_in(
    tx: &Transaction<'_>,
    aead: &Aead,
    key: &str,
    account: &Account<'_>,
    admission: Admission<'_>,
    now: i64,
) -> Result<String> {
    let connection = reader::active_connection(tx)?.ok_or(Error::Failure("source_changed"))?;
    let previous = existing(tx, &connection, account)?;
    let previous_key = match &previous {
        Some(p) if p.in_vault => vault::peek(tx, aead, &p.id, vault::KAVITA, true, now)?.map(|k| k.as_bytes().to_vec()),
        Some(p) => aead
            .decrypt(
                &p.fence,
                &wordperch_crypto::aad::kavita_key(&connection, &p.id, account.id),
            )
            .ok(),
        None => None,
    };
    let same_key = previous_key.as_deref().is_some_and(|k| constant_eq(k, key.as_bytes()));
    if let Some(p) = &previous {
        let same_account = p.created.as_deref().map_or(same_key, |c| c == account.created);
        if !same_account {
            return Err(Error::Failure("upstream_identity_changed"));
        }
    }
    if let Some(code) = admission.invitation {
        if !invitations::consume(tx, code, &connection, account.name, now)? {
            return Err(Error::Failure(invitations::refusal(tx, code, &connection, now)?));
        }
    } else if previous.is_none() && !admission.open && !admission.owner {
        return Err(Error::Failure("reader_admission_closed"));
    }
    let principal = match &previous {
        Some(p) => p.id.clone(),
        None => crate::uuid()?,
    };
    let keep = match &previous {
        Some(p) if same_key && p.in_vault => vault::peek(tx, aead, &p.id, vault::KAVITA, false, now)?.is_some(),
        _ => false,
    };
    let payload = if let (Some(p), true) = (&previous, keep) {
        p.fence.clone()
    } else {
        let mut generation = vec![0; 32];
        getrandom::fill(&mut generation).map_err(|e| Error::Random(e.to_string()))?;
        generation
    };
    tx.execute("DELETE FROM reader_session WHERE expiry<=?", [now])?;
    tx.execute(
        "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active,upstream_created_utc,key_in_vault)
         VALUES(?,?,?,?,?,1,?,1)
         ON CONFLICT(connection_id,upstream_id) DO UPDATE SET
            name=excluded.name,key_ciphertext=excluded.key_ciphertext,active=1,upstream_created_utc=excluded.upstream_created_utc,
            key_in_vault=1",
        params![principal, connection, account.id, account.name, payload, account.created],
    )?;
    if !keep {
        vault::link(tx, aead, &principal, vault::KAVITA, key, now)?;
    }
    let token = crate::secret_token()?;
    tx.execute(
        "INSERT INTO reader_session VALUES(?,?,?)",
        params![verifier(&token).as_slice(), principal, now + reader::SESSION_SECONDS],
    )?;
    Ok(token)
}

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
        if grant.key
            || grant.display
            || !tx.query_row_cached(
                "SELECT EXISTS(SELECT 1 FROM account_session a JOIN reader_session s ON a.verifier=s.verifier
             WHERE a.verifier=? AND s.reader_id=? AND s.expiry>?)",
                params![grant.digest.as_slice(), grant.id, now],
                |row| row.get::<_, bool>(0),
            )?
        {
            return Err(Error::Failure("sign_in_required"));
        }
        if tx.execute(
            "UPDATE OR IGNORE library_reader SET connection_id=?,upstream_id=?,upstream_created_utc=?,active=1
             WHERE id=? AND key_ciphertext=? AND
             (connection_id IS NULL OR (connection_id=? AND upstream_id=? AND upstream_created_utc=?))",
            params![
                connection,
                account.id,
                account.created,
                grant.id,
                grant.fence,
                connection,
                account.id,
                account.created
            ],
        )? != 1
        {
            return Err(Error::Failure("upstream_identity_changed"));
        }
    }
    relink(tx, aead, grant, connection, key, now)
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
    tx.execute(
        "DELETE FROM reader_session WHERE verifier NOT IN (SELECT verifier FROM account_session) AND reader_id=?",
        [principal],
    )?;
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

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

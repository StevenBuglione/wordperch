use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_crypto::tokens::verifier;

use crate::{Error, Result, invitations, reader, vault};

#[derive(Debug, Clone)]
pub struct Account<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub created: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Admission<'a> {
    pub invitation: Option<&'a str>,
    pub owner: bool,
    pub open: bool,
}

struct Existing {
    id: String,
    created: Option<String>,
    fence: Vec<u8>,
    in_vault: bool,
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
    let previous = tx
        .query_row(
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
    tx.execute("DELETE FROM reader_session WHERE reader_id=?", [principal])?;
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
    let mut query =
        tx.prepare("SELECT id,connection_id,upstream_id,key_ciphertext FROM library_reader WHERE key_in_vault=0")?;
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

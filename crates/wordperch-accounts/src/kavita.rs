//! Signing a reader in with their Kavita key (Kotlin `Library.signIn`): the account is checked with Kavita first,
//! then one transaction admits or refuses them, keeps the key in their vault and opens a session.

use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_crypto::tokens::verifier;

use crate::{Error, Result, invitations, reader, vault};

/// The account Kavita says a key belongs to.
#[derive(Debug, Clone)]
pub struct Account<'a> {
    /// Kavita's user id, as text: the reader's `upstream_id`.
    pub id: &'a str,
    pub name: &'a str,
    /// The creation time as Kotlin stores it.
    pub created: &'a str,
}

/// Who is signing in, and what admits them.
#[derive(Debug, Clone, Copy)]
pub struct Admission<'a> {
    pub invitation: Option<&'a str>,
    /// The owner's own browser may always admit an account.
    pub owner: bool,
    /// `WORDPERCH_ALLOW_READER_ADMISSION`: any account may join.
    pub open: bool,
}

struct Existing {
    id: String,
    created: Option<String>,
    fence: Vec<u8>,
    in_vault: bool,
}

/// Admits the reader whose Kavita `key` belongs to `account` and returns their new session token.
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
    // The same key, still usable in the vault, keeps its link generation; anything else is a new link.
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

/// Whether `account` is the Kavita account the reader signed in with (`relinkKavita`): the same id, and the same
/// creation time once one was read.
pub fn same_account(linked: &crate::upstream::Linked, account: &Account<'_>) -> bool {
    linked.upstream_id == account.id && linked.created.as_deref().is_none_or(|c| c == account.created)
}

/// `relinkKavita`'s transaction: once `grant` is still signed in the same way, `key` replaces the reader's Kavita key
/// in their vault, and a new link generation leaves work started under the old key out of date.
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

/// `unlinkKavita`: removes the reader's Kavita key. WordPerch can't reach their library without it, so the reader is
/// made inactive and every session of theirs ends.
pub fn unlink(tx: &Transaction<'_>, principal: &str, handle: &str, now: i64) -> Result<()> {
    vault::remove(tx, principal, handle, now)?;
    tx.execute("UPDATE library_reader SET active=0 WHERE id=?", [principal])?;
    tx.execute("DELETE FROM reader_session WHERE reader_id=?", [principal])?;
    Ok(())
}

/// `Library.moveKeysIntoVault`, run once at start when the library is served: every Kavita key still sealed in
/// `library_reader` by servers before #91 (`key_in_vault=0`) moves into its reader's vault, audited as the server's,
/// and a random link generation takes its place. `PRAGMA secure_delete` is on while the old values are overwritten,
/// so SQLite zeroes what they leave in the file. A key that doesn't open with this installation key stays as it is
/// until the reader signs in again. Returns how many keys moved.
///
/// # Errors
/// The database refused a read or write, or a key that opened isn't one the vault takes (Kotlin's start then fails
/// to serve the library; here the caller rolls the transaction back).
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

/// A reader row whose Kavita key is still sealed in it: id, connection, upstream id and the sealed key.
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

/// A column as JDBC's `getString` reads it: the upstream id is stored as an integer.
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
        // `decodeToString` replaces bytes that aren't UTF-8.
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

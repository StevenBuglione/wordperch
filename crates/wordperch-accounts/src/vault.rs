//! The credential vault's SQL (Kotlin `vault/CredentialVault.kt` `link` and `peek`) around the primitives in
//! `wordperch_crypto::vault`: each reader's data key, wrapped by the installation key, seals their secrets.

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_crypto::vault::{self, DataKey};
use wordperch_domain::kotlin;
use zeroize::Zeroizing;

use crate::{Error, Result};

const MAX_SECRET: usize = 8192;

/// A slot a reader keeps one secret in.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub kind: &'static str,
    pub provider: &'static str,
    pub method: &'static str,
}

/// The reader's Kavita account: its API key.
pub const KAVITA: Slot = Slot {
    kind: "library",
    provider: "kavita",
    method: "api_key",
};

fn existing_key(db: &Connection, aead: &Aead, principal: &str) -> Result<Option<DataKey>> {
    let wrapped: Option<Vec<u8>> = db
        .query_row(
            "SELECT wrapped_key FROM reader_vault_key WHERE principal_id=?",
            [principal],
            |row| row.get(0),
        )
        .optional()?;
    Ok(wrapped.and_then(|w| vault::unwrap_data_key(aead, principal, &w).ok()))
}

/// The usable secret in `slot`; with `refused`, also one the provider refused or that expired.
pub fn peek(
    db: &Connection,
    aead: &Aead,
    principal: &str,
    slot: Slot,
    refused: bool,
    now: i64,
) -> Result<Option<Zeroizing<String>>> {
    let row: Option<(String, Vec<u8>)> = db
        .query_row(
            "SELECT handle,ciphertext FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?
                AND (? OR (state='linked' AND (expires_at IS NULL OR expires_at>?)))",
            params![principal, slot.kind, slot.provider, refused, now],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((handle, sealed)) = row else { return Ok(None) };
    let Some(key) = existing_key(db, aead, principal)? else {
        return Ok(None);
    };
    let context = vault::secret_context(principal, &handle, slot.kind, slot.provider);
    Ok(vault::open(&key, &sealed, &context)
        .ok()
        .map(|plain| Zeroizing::new(String::from_utf8_lossy(&plain).into_owned())))
}

/// Links `secret` in `slot`, or replaces the one there under the same handle. Returns the handle.
pub fn link(tx: &Transaction<'_>, aead: &Aead, principal: &str, slot: Slot, secret: &str, now: i64) -> Result<String> {
    let value = if slot.method == "api_key" {
        kotlin::trim(secret)
    } else {
        secret
    };
    let length = kotlin::utf16_len(value);
    if length == 0 || length > MAX_SECRET || value.chars().any(kotlin::is_iso_control) {
        return Err(Error::Failure("invalid_credential"));
    }
    let existing: Option<String> = tx
        .query_row(
            "SELECT handle FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?",
            params![principal, slot.kind, slot.provider],
            |row| row.get(0),
        )
        .optional()?;
    let handle = if let Some(handle) = &existing {
        handle.clone()
    } else {
        crate::uuid()?
    };
    let key = if let Some(key) = existing_key(tx, aead, principal)? {
        key
    } else {
        let key = DataKey::generate().map_err(|e| Error::Random(e.to_string()))?;
        let wrapped = vault::wrap_data_key(aead, principal, &key).map_err(|_| Error::Internal("wrap"))?;
        tx.execute(
            "INSERT INTO reader_vault_key VALUES(?,?,?)",
            params![principal, wrapped, now],
        )?;
        key
    };
    let sealed = vault::seal(
        &key,
        value.as_bytes(),
        &vault::secret_context(principal, &handle, slot.kind, slot.provider),
    )
    .map_err(|e| Error::Random(e.to_string()))?;
    if existing.is_none() {
        tx.execute(
            "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,label,ciphertext,state,expires_at,created_at,updated_at)
             VALUES(?,?,?,?,?,NULL,?,'linked',NULL,?,?)",
            params![handle, principal, slot.kind, slot.provider, slot.method, sealed, now, now],
        )?;
    } else {
        tx.execute(
            "UPDATE reader_credential SET ciphertext=?,label=NULL,state='linked',expires_at=NULL,updated_at=? WHERE handle=?",
            params![sealed, now, handle],
        )?;
    }
    tx.execute(
        "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,?,'reader',?)",
        params![principal, handle, slot.kind, slot.provider, if existing.is_none() { "linked" } else { "replaced" }, now],
    )?;
    Ok(handle)
}

//! The credential vault's SQL (Kotlin `vault/CredentialVault.kt` `link` and `peek`) around the primitives in
//! `wordperch_crypto::vault`: each reader's data key, wrapped by the installation key, seals their secrets.

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tink::Aead;
use wordperch_crypto::vault::{self, DataKey};
use wordperch_domain::kotlin;
use zeroize::Zeroizing;

use crate::{Error, Result};

const MAX_SECRET: usize = 8192;

/// A slot a reader keeps one secret in (Kotlin `VaultSlot`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub kind: &'static str,
    pub provider: &'static str,
    pub method: &'static str,
    pub title: &'static str,
    /// Whether a reader may paste this secret through Settings; otherwise only the provider's own sign-in writes it.
    pub reader_linked: bool,
}

/// The reader's Kavita account: its API key.
pub const KAVITA: Slot = Slot {
    kind: "library",
    provider: "kavita",
    method: "api_key",
    title: "Kavita account",
    reader_linked: true,
};
/// A reader's own OpenRouter API key.
pub const OPENROUTER: Slot = Slot {
    kind: "intelligence",
    provider: "openrouter",
    method: "api_key",
    title: "OpenRouter API key",
    reader_linked: true,
};
/// A reader's own API key for the `openai` provider.
pub const OPENAI: Slot = Slot {
    kind: "intelligence",
    provider: "openai",
    method: "api_key",
    title: "OpenAI API key",
    reader_linked: true,
};
/// The tokens Codex's own device sign-in left: only that sign-in writes them.
pub const CODEX: Slot = Slot {
    kind: "intelligence",
    provider: "codex",
    method: "oauth",
    title: "Codex sign-in",
    reader_linked: false,
};

/// The fixed slots, in the order Settings lists them.
pub const SLOTS: [Slot; 4] = [KAVITA, OPENROUTER, OPENAI, CODEX];

/// What starts the provider of another library's slot.
const MEMBER: &str = "member-";

/// The title of a slot by its kind and provider (`VaultSlot.of(...)?.title`): a fixed slot's, "Library account" for
/// another library's, or `None`.
pub fn title(kind: &str, provider: &str) -> Option<&'static str> {
    if let Some(slot) = fixed(kind, provider) {
        return Some(slot.title);
    }
    let member = provider.strip_prefix(MEMBER).map(kotlin::utf16_len);
    (kind == "library" && member.is_some_and(|n| (1..=16).contains(&n))).then_some("Library account")
}

/// One of the fixed slots by kind and provider.
pub fn fixed(kind: &str, provider: &str) -> Option<Slot> {
    SLOTS.into_iter().find(|s| s.kind == kind && s.provider == provider)
}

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

/// A secret and its label as `link` checks them, before the installation key is needed: an API key trimmed, 1 to
/// 8192 characters without control characters; a label trimmed, empty as none, at most 60 characters.
pub fn checked<'a>(slot: Slot, secret: &'a str, label: Option<&'a str>) -> Result<(&'a str, Option<&'a str>)> {
    let value = if slot.method == "api_key" {
        kotlin::trim(secret)
    } else {
        secret
    };
    let length = kotlin::utf16_len(value);
    if length == 0 || length > MAX_SECRET || value.chars().any(kotlin::is_iso_control) {
        return Err(Error::Failure("invalid_credential"));
    }
    let name = label.map(kotlin::trim).filter(|n| !n.is_empty());
    if name.is_some_and(|n| kotlin::utf16_len(n) > 60 || n.chars().any(kotlin::is_iso_control)) {
        return Err(Error::Failure("invalid_credential"));
    }
    Ok((value, name))
}

/// Links `secret` in `slot` without a label, or replaces the one there under the same handle. Returns the handle.
pub fn link(tx: &Transaction<'_>, aead: &Aead, principal: &str, slot: Slot, secret: &str, now: i64) -> Result<String> {
    link_labelled(tx, aead, principal, slot, secret, None, now)
}

fn data_key(tx: &Transaction<'_>, aead: &Aead, principal: &str, now: i64) -> Result<DataKey> {
    if let Some(key) = existing_key(tx, aead, principal)? {
        return Ok(key);
    }
    let key = DataKey::generate().map_err(|e| Error::Random(e.to_string()))?;
    let wrapped = vault::wrap_data_key(aead, principal, &key).map_err(|_| Error::Internal("wrap"))?;
    tx.execute(
        "INSERT INTO reader_vault_key VALUES(?,?,?)",
        params![principal, wrapped, now],
    )?;
    Ok(key)
}

/// Kotlin's `link`: the secret sealed in `slot` with `label`, a new handle or the one there, and the audit row.
pub fn link_labelled(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    slot: Slot,
    secret: &str,
    label: Option<&str>,
    now: i64,
) -> Result<String> {
    link_as(tx, aead, principal, (slot, secret, label), "reader", now)
}

/// Kotlin's `link(..., actor = "server")`: [`link`] audited as the server's, for the keys the server moves itself
/// (`Library.moveKeysIntoVault`).
pub fn link_by_server(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    slot: Slot,
    secret: &str,
    now: i64,
) -> Result<String> {
    link_as(tx, aead, principal, (slot, secret, None), "server", now)
}

/// Compare-and-swap (Kotlin `replaceIf`, #170, #175): replaces `principal`'s secret in `slot` with `secret` only
/// while it is still exactly `expected` and usable, in the caller's transaction, audited as the server's. Returns
/// whether it did. A sign-in, a removal or a refusal recorded since `expected` was read wins.
pub fn replace_if(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    slot: Slot,
    expected: &str,
    secret: &str,
    now: i64,
) -> Result<bool> {
    let current = peek(tx, aead, principal, slot, false, now)?;
    if current.as_deref().map(String::as_str) != Some(expected) {
        return Ok(false);
    }
    link_as(tx, aead, principal, (slot, secret, None), "server", now)?;
    Ok(true)
}

fn link_as(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    (slot, secret, label): (Slot, &str, Option<&str>),
    actor: &str,
    now: i64,
) -> Result<String> {
    let (value, name) = checked(slot, secret, label)?;
    let existing = handle_of(tx, principal, slot)?;
    let handle = if let Some(handle) = &existing {
        handle.clone()
    } else {
        crate::uuid()?
    };
    let key = data_key(tx, aead, principal, now)?;
    let sealed = vault::seal(
        &key,
        value.as_bytes(),
        &vault::secret_context(principal, &handle, slot.kind, slot.provider),
    )
    .map_err(|e| Error::Random(e.to_string()))?;
    if existing.is_none() {
        tx.execute(
            "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,label,ciphertext,state,expires_at,created_at,updated_at)
             VALUES(?,?,?,?,?,?,?,'linked',NULL,?,?)",
            params![handle, principal, slot.kind, slot.provider, slot.method, name, sealed, now, now],
        )?;
    } else {
        tx.execute(
            "UPDATE reader_credential SET ciphertext=?,label=?,state='linked',expires_at=NULL,updated_at=? WHERE handle=?",
            params![sealed, name, now, handle],
        )?;
    }
    let action = if existing.is_none() { "linked" } else { "replaced" };
    audit(tx, principal, &handle, slot.kind, slot.provider, action, actor, now)?;
    Ok(handle)
}

/// The handle in `slot` for `principal`, whatever its state.
fn handle_of(db: &Connection, principal: &str, slot: Slot) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT handle FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?",
            params![principal, slot.kind, slot.provider],
            |row| row.get(0),
        )
        .optional()?)
}

#[expect(clippy::too_many_arguments, reason = "the audit table's own columns")]
fn audit(
    db: &Connection,
    principal: &str,
    handle: &str,
    kind: &str,
    provider: &str,
    action: &str,
    actor: &str,
    now: i64,
) -> Result<()> {
    db.execute(
        "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,?,?,?)",
        params![principal, handle, kind, provider, action, actor, now],
    )?;
    Ok(())
}

/// What anyone but the host sees of a credential (`CredentialStatus`): that it exists and its state, never its value.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub handle: String,
    pub kind: String,
    pub provider: String,
    pub method: String,
    pub title: String,
    pub label: Option<String>,
    pub state: String,
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_used_at: Option<i64>,
}

/// The reader's credentials by kind and provider; one past its expiry is `expired`.
pub fn statuses(db: &Connection, principal: &str, now: i64) -> Result<Vec<Status>> {
    let mut statement = db.prepare(
        "SELECT handle,kind,provider,method,label,state,expires_at,created_at,updated_at,last_used_at
         FROM reader_credential WHERE principal_id=? ORDER BY kind,provider",
    )?;
    let rows = statement.query_map([principal], |row| {
        let kind: String = row.get(1)?;
        let provider: String = row.get(2)?;
        let expires_at: Option<i64> = row.get(6)?;
        let state: String = row.get(5)?;
        Ok(Status {
            handle: row.get(0)?,
            title: title(&kind, &provider).map_or_else(|| provider.clone(), str::to_owned),
            kind,
            provider,
            method: row.get(3)?,
            label: row.get(4)?,
            state: if expires_at.is_some_and(|e| e <= now) {
                "expired".to_owned()
            } else {
                state
            },
            expires_at,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
            last_used_at: row.get(9)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The kind and provider of the reader's `handle`, or `None` when it isn't theirs.
pub fn slot_of(db: &Connection, principal: &str, handle: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row(
            "SELECT kind,provider FROM reader_credential WHERE principal_id=? AND handle=?",
            params![principal, handle],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

/// Removes one of the reader's own credentials; a handle that isn't theirs is not found.
pub fn remove(tx: &Transaction<'_>, principal: &str, handle: &str, now: i64) -> Result<()> {
    let removed: Option<(String, String)> = tx
        .query_row(
            "DELETE FROM reader_credential WHERE principal_id=? AND handle=? RETURNING kind,provider",
            params![principal, handle],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (kind, provider) = removed.ok_or(Error::Failure("credential_not_found"))?;
    audit(tx, principal, handle, &kind, &provider, "removed", "reader", now)
}

/// Marks a credential the provider refused (`needsRelink`), so Settings asks the reader to link it again.
pub fn needs_relink(tx: &Transaction<'_>, principal: &str, slot: Slot, now: i64) -> Result<()> {
    let handle: Option<String> = tx
        .query_row(
            "UPDATE reader_credential SET state='needs_relink',updated_at=? WHERE principal_id=? AND kind=? AND provider=? AND state='linked'
             RETURNING handle",
            params![now, principal, slot.kind, slot.provider],
            |row| row.get(0),
        )
        .optional()?;
    match handle {
        Some(handle) => audit(
            tx,
            principal,
            &handle,
            slot.kind,
            slot.provider,
            "needs_relink",
            "server",
            now,
        ),
        None => Ok(()),
    }
}

/// How finely the time of last use is kept, in seconds.
const USE_RESOLUTION: i64 = 300;

/// The usable secret in `slot` as `use` reads it, and whether its time of last use is stale enough to write.
pub fn opened(
    db: &Connection,
    aead: &Aead,
    principal: &str,
    slot: Slot,
    now: i64,
) -> Result<Option<(Zeroizing<String>, bool)>> {
    let last_used: Option<Option<i64>> = db
        .query_row(
            "SELECT last_used_at FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?
                AND state='linked' AND (expires_at IS NULL OR expires_at>?)",
            params![principal, slot.kind, slot.provider, now],
            |row| row.get(0),
        )
        .optional()?;
    let Some(last_used) = last_used else { return Ok(None) };
    let secret = peek(db, aead, principal, slot, false, now)?;
    Ok(secret.map(|s| (s, last_used.is_none_or(|at| now - at >= USE_RESOLUTION))))
}

/// Records that the secret in `slot` was used now.
pub fn mark_used(tx: &Transaction<'_>, principal: &str, slot: Slot, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE reader_credential SET last_used_at=? WHERE principal_id=? AND kind=? AND provider=?",
        params![now, principal, slot.kind, slot.provider],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

    use rusqlite::Connection;

    use super::*;

    fn database() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
        )
        .unwrap();
        for migration in wordperch_store::migrations() {
            db.execute_batch(migration.sql).unwrap();
        }
        db.execute_batch(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);",
        )
        .unwrap();
        db
    }

    #[test]
    fn replace_if_swaps_only_the_secret_it_was_given() {
        let mut db = database();
        let aead = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let tx = db.transaction().unwrap();
        assert!(!replace_if(&tx, &aead, "ann", CODEX, "first", "second", 10).unwrap());
        link(&tx, &aead, "ann", CODEX, "first", 10).unwrap();
        assert!(!replace_if(&tx, &aead, "ann", CODEX, "older", "second", 11).unwrap());
        assert!(replace_if(&tx, &aead, "ann", CODEX, "first", "second", 12).unwrap());
        let kept = peek(&tx, &aead, "ann", CODEX, false, 12).unwrap().unwrap();
        assert_eq!(kept.as_str(), "second");
        let actors: Vec<String> = tx
            .prepare("SELECT action||':'||actor FROM credential_audit ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(actors, ["linked:reader", "replaced:server"]);
        // A refusal recorded since wins: the slot no longer holds a usable secret.
        needs_relink(&tx, "ann", CODEX, 13).unwrap();
        assert!(!replace_if(&tx, &aead, "ann", CODEX, "second", "third", 14).unwrap());
    }
}

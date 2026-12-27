mod history;
mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_core::utf16;
use wordperch_crypto::tink::Aead;
use wordperch_crypto::vault::{self, DataKey};
use wordperch_store::CachedReads as _;
use zeroize::Zeroizing;

use crate::{Error, Result, display};
pub use wordperch_accounts_api::vault::{
    CODEX, CredentialSlot, Entry, KAVITA, OPENAI, OPENROUTER, SLOTS, Slot, Status, Swap,
};

const MAX_SECRET: usize = 8192;

const MEMBER: &str = "member-";

pub fn title(kind: &str, provider: &str) -> Option<&'static str> {
    if let Some(slot) = fixed(kind, provider) {
        return Some(slot.title);
    }
    let member = provider.strip_prefix(MEMBER).map(utf16::utf16_len);
    (kind == "library" && member.is_some_and(|n| (1..=16).contains(&n))).then_some("Library account")
}

pub fn fixed(kind: &str, provider: &str) -> Option<Slot> {
    SLOTS.into_iter().find(|s| s.kind == kind && s.provider == provider)
}

fn current_key(db: &Connection, principal: &str) -> Result<Option<Vec<u8>>> {
    Ok(db
        .query_row_cached(
            "SELECT wrapped_key FROM reader_vault_key WHERE principal_id=?",
            [principal],
            |row| row.get(0),
        )
        .optional()?)
}

fn keys_before(db: &Connection, principal: &str) -> Result<Vec<Vec<u8>>> {
    let mut statement = db.prepare_cached(
        "SELECT wrapped_key FROM reader_vault_key_before WHERE principal_id=? ORDER BY created_at DESC",
    )?;
    let found = statement.query_map([principal], |row| row.get(0))?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

fn reader_key(aead: &Aead, principal: &str, wrapped: &[u8]) -> Option<DataKey> {
    vault::unwrap_data_key(aead, principal, wrapped).ok()
}

pub fn peek(
    db: &Connection,
    aead: &Aead,
    principal: &str,
    slot: CredentialSlot<'_>,
    refused: bool,
    now: i64,
) -> Result<Option<Zeroizing<String>>> {
    let row: Option<(String, Vec<u8>)> = db
        .query_row_cached(
            "SELECT handle,ciphertext FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?
                AND (? OR (state='linked' AND (expires_at IS NULL OR expires_at>?)))",
            params![principal, slot.kind, slot.provider, refused, now],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((handle, sealed)) = row else { return Ok(None) };
    let context = vault::secret_context(principal, &handle, slot.kind, slot.provider);
    let read = |wrapped: &[u8]| {
        let plain = vault::open(&reader_key(aead, principal, wrapped)?, &sealed, &context).ok()?;
        Some(Zeroizing::new(String::from_utf8_lossy(&plain).into_owned()))
    };
    if let Some(secret) = current_key(db, principal)?.as_deref().and_then(read) {
        return Ok(Some(secret));
    }
    Ok(keys_before(db, principal)?.iter().find_map(|wrapped| read(wrapped)))
}

pub fn checked<'a>(
    slot: CredentialSlot<'_>,
    secret: &'a str,
    label: Option<&'a str>,
) -> Result<(&'a str, Option<&'a str>)> {
    let value = if slot.method == "api_key" {
        utf16::trim(secret)
    } else {
        secret
    };
    let length = utf16::utf16_len(value);
    if length == 0 || length > MAX_SECRET || value.chars().any(utf16::is_iso_control) {
        return Err(Error::Failure("invalid_credential"));
    }
    let name = label.map(utf16::trim).filter(|n| !n.is_empty());
    if name.is_some_and(|n| utf16::utf16_len(n) > 60 || n.chars().any(utf16::is_iso_control)) {
        return Err(Error::Failure("invalid_credential"));
    }
    Ok((value, name))
}

pub fn link(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    slot: CredentialSlot<'_>,
    secret: &str,
    now: i64,
) -> Result<String> {
    link_labelled(
        tx,
        aead,
        principal,
        Entry {
            slot,
            secret,
            label: None,
        },
        now,
    )
}

fn data_key(tx: &Transaction<'_>, aead: &Aead, principal: &str, now: i64) -> Result<DataKey> {
    let current = current_key(tx, principal)?;
    if let Some(key) = current
        .as_deref()
        .and_then(|wrapped| reader_key(aead, principal, wrapped))
    {
        return Ok(key);
    }
    let again = keys_before(tx, principal)?
        .into_iter()
        .find_map(|wrapped| reader_key(aead, principal, &wrapped).map(|key| (key, wrapped)));
    let (key, wrapped) = if let Some(found) = again {
        found
    } else {
        let key = DataKey::generate().map_err(|e| Error::Random(e.to_string()))?;
        let wrapped = vault::wrap_data_key(aead, principal, &key).map_err(|_| Error::Internal("wrap"))?;
        (key, wrapped)
    };
    tx.execute(
        "INSERT INTO reader_vault_key_before SELECT principal_id,wrapped_key,created_at FROM reader_vault_key WHERE principal_id=?",
        [principal],
    )?;
    tx.execute(
        "DELETE FROM reader_vault_key_before WHERE principal_id=? AND wrapped_key=?",
        params![principal, wrapped],
    )?;
    tx.execute(
        "INSERT INTO reader_vault_key VALUES(?,?,?)
         ON CONFLICT(principal_id) DO UPDATE SET wrapped_key=excluded.wrapped_key,created_at=excluded.created_at",
        params![principal, wrapped, now],
    )?;
    Ok(key)
}

pub fn link_labelled(tx: &Transaction<'_>, aead: &Aead, principal: &str, entry: Entry<'_>, now: i64) -> Result<String> {
    link_as(tx, aead, principal, entry, "reader", now)
}

pub fn link_by_server(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    slot: CredentialSlot<'_>,
    secret: &str,
    now: i64,
) -> Result<String> {
    let entry = Entry {
        slot,
        secret,
        label: None,
    };
    link_as(tx, aead, principal, entry, "server", now)
}

pub fn replace_if(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    slot: CredentialSlot<'_>,
    Swap { expected, secret }: Swap<'_>,
    now: i64,
) -> Result<bool> {
    let current = peek(tx, aead, principal, slot, false, now)?;
    if current.as_deref().map(String::as_str) != Some(expected) {
        return Ok(false);
    }
    let entry = Entry {
        slot,
        secret,
        label: None,
    };
    link_as(tx, aead, principal, entry, "server", now)?;
    Ok(true)
}

fn link_as(
    tx: &Transaction<'_>,
    aead: &Aead,
    principal: &str,
    Entry { slot, secret, label }: Entry<'_>,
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
    let by_use = slot.kind == "intelligence" && slot.method == "api_key";
    if by_use && !display::pays_by_use(tx, principal)? {
        display::only_plans(tx, principal)?;
    }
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
    audit(tx, principal, &handle, (slot.kind, slot.provider), (action, actor), now)?;
    Ok(handle)
}

fn handle_of(db: &Connection, principal: &str, slot: CredentialSlot<'_>) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT handle FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?",
            params![principal, slot.kind, slot.provider],
            |row| row.get(0),
        )
        .optional()?)
}

fn audit(
    db: &Connection,
    principal: &str,
    handle: &str,
    (kind, provider): (&str, &str),
    (action, actor): (&str, &str),
    now: i64,
) -> Result<()> {
    db.execute(
        "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,?,?,?)",
        params![principal, handle, kind, provider, action, actor, now],
    )?;
    Ok(())
}

pub fn providers(db: &Connection, kind: &str) -> Result<Vec<String>> {
    let mut statement =
        db.prepare_cached("SELECT DISTINCT provider FROM reader_credential WHERE kind=? ORDER BY provider")?;
    let found = statement.query_map([kind], |row| row.get(0))?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

pub fn statuses(db: &Connection, principal: &str, now: i64) -> Result<Vec<Status>> {
    let mut statement = db.prepare_cached(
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

pub fn slot_of(db: &Connection, principal: &str, handle: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT kind,provider FROM reader_credential WHERE principal_id=? AND handle=?",
            params![principal, handle],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

pub fn remove_every(tx: &Transaction<'_>, kind: &str, provider: &str, now: i64) -> Result<usize> {
    let held: Vec<(String, String)> = tx
        .prepare_cached("SELECT principal_id, handle FROM reader_credential WHERE kind=? AND provider=?")?
        .query_map([kind, provider], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (principal, handle) in &held {
        remove_as(tx, "owner", principal, handle, now)?;
    }
    Ok(held.len())
}

pub fn remove(tx: &Transaction<'_>, principal: &str, handle: &str, now: i64) -> Result<()> {
    remove_as(tx, "reader", principal, handle, now)
}

fn remove_as(tx: &Transaction<'_>, actor: &str, principal: &str, handle: &str, now: i64) -> Result<()> {
    let removed: Option<(String, String)> = tx
        .query_row_cached(
            "DELETE FROM reader_credential WHERE principal_id=? AND handle=? RETURNING kind,provider",
            params![principal, handle],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (kind, provider) = removed.ok_or(Error::Failure("credential_not_found"))?;
    audit(tx, principal, handle, (&kind, &provider), ("removed", actor), now)
}

pub fn needs_relink(tx: &Transaction<'_>, principal: &str, slot: CredentialSlot<'_>, now: i64) -> Result<()> {
    let handle: Option<String> = tx
        .query_row_cached(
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
            (slot.kind, slot.provider),
            ("needs_relink", "server"),
            now,
        ),
        None => Ok(()),
    }
}

const USE_RESOLUTION: i64 = 300;

pub fn opened(
    db: &Connection,
    aead: &Aead,
    principal: &str,
    slot: CredentialSlot<'_>,
    now: i64,
) -> Result<Option<(Zeroizing<String>, bool)>> {
    let last_used: Option<Option<i64>> = db
        .query_row_cached(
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

pub fn mark_used(tx: &Transaction<'_>, principal: &str, slot: CredentialSlot<'_>, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE reader_credential SET last_used_at=? WHERE principal_id=? AND kind=? AND provider=?",
        params![now, principal, slot.kind, slot.provider],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {

    use rusqlite::Connection;

    use super::*;

    pub(super) fn database() -> Connection {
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

    fn secret(db: &Connection, aead: &Aead, reader: &str, slot: Slot) -> Option<String> {
        peek(db, aead, reader, slot, false, 20)
            .unwrap()
            .map(|secret| secret.as_str().to_owned())
    }

    fn fits(db: &Connection, aead: &Aead) -> bool {
        wordperch_store::every_lock_opens(db, |lock| aead.may_open(lock)).unwrap()
    }

    #[test]
    fn a_wrong_key_file_costs_only_what_was_linked_again_under_it() {
        let mut db = database();
        db.execute_batch(
            "INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ben','c1',2,'Ben',x'01',1);",
        )
        .unwrap();
        let right = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let wrong = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let tx = db.transaction().unwrap();
        link(&tx, &right, "ann", CODEX, "ann's sign-in", 10).unwrap();
        let handle = link(&tx, &right, "ann", OPENROUTER, "ann's key", 10).unwrap();
        link(&tx, &right, "ben", CODEX, "ben's sign-in", 10).unwrap();

        assert!(fits(&tx, &right));
        assert!(!fits(&tx, &wrong));
        assert_eq!(secret(&tx, &wrong, "ann", OPENROUTER), None);
        assert_eq!(
            link(&tx, &wrong, "ann", OPENROUTER, "linked again", 12).unwrap(),
            handle
        );
        assert_eq!(secret(&tx, &wrong, "ann", OPENROUTER).as_deref(), Some("linked again"));
        assert_eq!(secret(&tx, &wrong, "ann", CODEX), None);
        assert!(!fits(&tx, &wrong), "ben's sign-in still doesn't open");
        assert!(fits(&tx, &right), "every reader has a key that opens");

        assert_eq!(secret(&tx, &right, "ben", CODEX).as_deref(), Some("ben's sign-in"));
        assert_eq!(secret(&tx, &right, "ann", CODEX).as_deref(), Some("ann's sign-in"));
        assert_eq!(secret(&tx, &right, "ann", OPENROUTER), None);

        link(&tx, &right, "ann", OPENROUTER, "ann's newest key", 14).unwrap();
        assert_eq!(
            secret(&tx, &right, "ann", OPENROUTER).as_deref(),
            Some("ann's newest key")
        );
        assert_eq!(secret(&tx, &right, "ann", CODEX).as_deref(), Some("ann's sign-in"));
        let current = current_key(&tx, "ann").unwrap().unwrap();
        assert!(reader_key(&right, "ann", &current).is_some());
        assert_eq!(keys_before(&tx, "ann").unwrap().len(), 1);
        assert!(fits(&tx, &right));
        assert_eq!(keys_before(&tx, "ben").unwrap(), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn a_reader_links_everything_again_when_the_right_key_file_is_gone() {
        let mut db = database();
        let lost = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let new = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let tx = db.transaction().unwrap();
        link(&tx, &lost, "ann", CODEX, "old sign-in", 10).unwrap();
        link(&tx, &lost, "ann", OPENROUTER, "old key", 10).unwrap();
        link(&tx, &new, "ann", OPENROUTER, "new key", 12).unwrap();
        link(&tx, &new, "ann", CODEX, "new sign-in", 13).unwrap();
        assert_eq!(secret(&tx, &new, "ann", OPENROUTER).as_deref(), Some("new key"));
        assert_eq!(secret(&tx, &new, "ann", CODEX).as_deref(), Some("new sign-in"));
    }

    #[test]
    fn replace_if_swaps_only_the_secret_it_was_given() {
        let mut db = database();
        let aead = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
        let tx = db.transaction().unwrap();
        assert!(
            !replace_if(
                &tx,
                &aead,
                "ann",
                CODEX,
                Swap {
                    expected: "first",
                    secret: "second"
                },
                10
            )
            .unwrap()
        );
        link(&tx, &aead, "ann", CODEX, "first", 10).unwrap();
        assert!(
            !replace_if(
                &tx,
                &aead,
                "ann",
                CODEX,
                Swap {
                    expected: "older",
                    secret: "second"
                },
                11
            )
            .unwrap()
        );
        assert!(
            replace_if(
                &tx,
                &aead,
                "ann",
                CODEX,
                Swap {
                    expected: "first",
                    secret: "second"
                },
                12
            )
            .unwrap()
        );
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
        needs_relink(&tx, "ann", CODEX, 13).unwrap();
        assert!(
            !replace_if(
                &tx,
                &aead,
                "ann",
                CODEX,
                Swap {
                    expected: "second",
                    secret: "third"
                },
                14
            )
            .unwrap()
        );
    }
}

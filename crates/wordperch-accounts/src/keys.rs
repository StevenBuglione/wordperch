//! Scripts' API keys: creating, listing and revoking them (Kotlin `keys/ApiKeys.kt`). Checking a key on a request
//! stays in Kotlin until every route has moved.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};
use wordperch_crypto::tokens::{API_KEY_PREFIX, prefixed_secret, verifier};
use wordperch_domain::kotlin;

use crate::{Error, Result};

/// The scopes, in the order Kotlin's `ApiScope` declares and stores them.
const SCOPES: [&str; 5] = ["library:read", "notes:read", "notes:write", "progress:read", "admin"];
const MAX_ACTIVE: i64 = 20;
const MAX_LIBRARIES: usize = 50;
const MAX_DAYS: i64 = 3_650;
const RECENT: i64 = 20;

/// `ApiKeyInput`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Input {
    pub label: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    pub libraries: Option<Vec<String>>,
    #[serde(default)]
    pub expires_in_days: Option<i32>,
}

/// One request a key made.
#[derive(Debug, Serialize)]
pub struct Use {
    pub method: String,
    pub path: String,
    pub status: i64,
    pub at: i64,
}

/// A key as its owner sees it, every field written.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub scopes: Vec<String>,
    pub libraries: Option<Vec<String>>,
    pub created_at: i64,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub expired: bool,
    pub uses: i64,
    pub recent: Vec<Use>,
}

/// A library a reader's key can be limited to.
#[derive(Debug, Serialize)]
pub struct Library {
    pub id: String,
    pub name: String,
}

/// `ApiKeyList`: the keys, and for a reader the libraries a new key can be limited to.
#[derive(Debug, Serialize)]
pub struct List {
    pub keys: Vec<Key>,
    pub libraries: Vec<Library>,
}

/// A new key; `secret` is shown this once.
#[derive(Debug, Serialize)]
pub struct Created {
    pub key: Key,
    pub secret: String,
}

fn invalid() -> Error {
    Error::Failure("invalid_api_key")
}

/// Creates a key for the reader `principal`, or the owner's when it is `None`.
pub fn create(db: &Transaction<'_>, principal: Option<&str>, input: &Input, now: i64) -> Result<Created> {
    let name = kotlin::trim(&input.label);
    if name.is_empty() || kotlin::utf16_len(name) > 60 || name.chars().any(kotlin::is_iso_control) {
        return Err(invalid());
    }
    let allowed: &[&str] = if principal.is_none() {
        &SCOPES[4..]
    } else {
        &SCOPES[..4]
    };
    if input.scopes.iter().any(|s| !SCOPES.contains(&s.as_str())) {
        return Err(invalid());
    }
    if input.scopes.is_empty() || input.scopes.iter().any(|s| !allowed.contains(&s.as_str())) {
        return Err(invalid());
    }
    let libraries = input.libraries.as_ref().map(|list| {
        let mut seen = Vec::<String>::new();
        for id in list.iter().map(|id| kotlin::trim(id)) {
            if !seen.iter().any(|s| s == id) {
                seen.push(id.to_owned());
            }
        }
        seen
    });
    if let Some(list) = &libraries
        && (principal.is_none()
            || list.is_empty()
            || list.len() > MAX_LIBRARIES
            || list
                .iter()
                .any(|id| id.is_empty() || kotlin::utf16_len(id) > 200 || id.chars().any(kotlin::is_iso_control)))
    {
        return Err(invalid());
    }
    let days = input.expires_in_days.map(i64::from);
    if days.is_some_and(|d| !(1..=MAX_DAYS).contains(&d)) {
        return Err(invalid());
    }
    let active: i64 = db.query_row(
        "SELECT COUNT(*) FROM api_key WHERE kind='script' AND principal_id IS ? AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>?)",
        params![principal, now],
        |row| row.get(0),
    )?;
    if active >= MAX_ACTIVE {
        return Err(Error::Failure("api_key_limit"));
    }
    let id = crate::uuid()?;
    let secret = prefixed_secret(API_KEY_PREFIX).map_err(|e| Error::Random(e.to_string()))?;
    let hint = &secret[secret.len() - 4..];
    let scopes = SCOPES
        .iter()
        .filter(|s| input.scopes.iter().any(|i| i == *s))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let libraries = libraries
        .map(|l| serde_json::to_string(&l))
        .transpose()
        .map_err(|_| invalid())?;
    db.execute(
        "INSERT INTO api_key(id,principal_id,kind,label,hint,verifier,scopes,libraries,created_at,expires_at)
         VALUES(?,?,'script',?,?,?,?,?,?,?)",
        params![
            id,
            principal,
            name,
            hint,
            verifier(&secret).as_slice(),
            scopes,
            libraries,
            now,
            days.map(|d| now + d * 86_400)
        ],
    )?;
    let key = list(db, principal, now)?
        .keys
        .into_iter()
        .find(|k| k.id == id)
        .ok_or(Error::Internal(
            "Collection contains no element matching the predicate.",
        ))?;
    Ok(Created { key, secret })
}

/// The reader's script keys, or the owner's when `principal` is `None`: live ones first, then expired and revoked.
pub fn list(db: &Connection, principal: Option<&str>, now: i64) -> Result<List> {
    let mut recent = HashMap::<String, Vec<Use>>::new();
    let mut query = db.prepare(
        "SELECT key_id, method, path, status, at FROM (
            SELECT u.*, ROW_NUMBER() OVER (PARTITION BY u.key_id ORDER BY u.at DESC, u.id DESC) AS n
            FROM api_key_use u JOIN api_key k ON k.id=u.key_id WHERE k.kind='script' AND k.principal_id IS ?
        ) WHERE n<=? ORDER BY at DESC, id DESC",
    )?;
    let mut rows = query.query(params![principal, RECENT])?;
    while let Some(row) = rows.next()? {
        recent.entry(row.get(0)?).or_default().push(Use {
            method: row.get(1)?,
            path: row.get(2)?,
            status: row.get(3)?,
            at: row.get(4)?,
        });
    }
    let mut query = db.prepare(
        "SELECT k.id, k.label, k.hint, k.scopes, k.libraries, k.created_at, k.expires_at, k.last_used_at, k.revoked_at,
            (SELECT COUNT(*) FROM api_key_use u WHERE u.key_id=k.id)
         FROM api_key k WHERE k.kind='script' AND k.principal_id IS ?
         ORDER BY k.revoked_at IS NOT NULL, (k.expires_at IS NOT NULL AND k.expires_at<=?), k.created_at DESC, k.id",
    )?;
    let mut rows = query.query(params![principal, now])?;
    let mut keys = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let scopes: String = row.get(3)?;
        let libraries: Option<String> = row.get(4)?;
        let expires_at: Option<i64> = row.get(6)?;
        keys.push(Key {
            label: row.get(1)?,
            hint: row.get(2)?,
            scopes: scopes.split(' ').filter(|s| !s.is_empty()).map(str::to_owned).collect(),
            libraries: libraries
                .map(|l| serde_json::from_str(&l))
                .transpose()
                .map_err(|_| Error::Internal("a key's libraries are not a list"))?,
            created_at: row.get(5)?,
            expires_at,
            last_used_at: row.get(7)?,
            revoked_at: row.get(8)?,
            expired: expires_at.is_some_and(|e| e <= now),
            uses: row.get(9)?,
            recent: recent.remove(&id).unwrap_or_default(),
            id,
        });
    }
    Ok(List {
        keys,
        libraries: Vec::new(),
    })
}

/// Revokes a key the reader `principal`, or the owner, made. Revoking it again changes nothing.
pub fn revoke(db: &Transaction<'_>, principal: Option<&str>, id: &str, now: i64) -> Result<()> {
    let known = db
        .query_row(
            "SELECT revoked_at FROM api_key WHERE kind='script' AND id=? AND principal_id IS ?",
            params![id, principal],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !known {
        return Err(Error::Failure("api_key_not_found"));
    }
    db.execute(
        "UPDATE api_key SET revoked_at=? WHERE kind='script' AND id=? AND principal_id IS ? AND revoked_at IS NULL",
        params![now, id, principal],
    )?;
    Ok(())
}

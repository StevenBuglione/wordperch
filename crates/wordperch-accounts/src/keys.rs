//! Scripts' API keys: creating, listing and revoking them, and checking one on a request (Kotlin `keys/ApiKeys.kt`):
//! [`bearer`] finds a key in `Authorization`, [`authenticate`] checks it, [`scope_for`] says which routes it may call
//! (`ApiRoutes`) and [`log_use`] keeps the request in its use log. A reader's key also acts as its reader when it is
//! the reader cookie (`crate::reader::grant`).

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
/// How long the use log keeps each request: 90 days.
const KEEP_USES_SECONDS: i64 = 90 * 86_400;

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

/// `ApiKeys.TOKEN`: `wpk_` and 43 characters of unpadded base64url.
pub fn token_shaped(token: &str) -> bool {
    token.strip_prefix(API_KEY_PREFIX).is_some_and(crate::token_shaped)
}

/// `ApiKeys.bearer`: the key in a `Bearer` `Authorization` value (at most 200 characters, the scheme in any case,
/// trimmed as Kotlin trims), or `None` when it isn't a script key in form.
pub fn bearer(header: &str) -> Option<&str> {
    let scheme = header.get(..7).filter(|s| s.eq_ignore_ascii_case("bearer "))?;
    let token = kotlin::trim(&header[scheme.len()..]);
    (kotlin::utf16_len(header) <= 200 && token_shaped(token)).then_some(token)
}

/// `ApiRoutes`: every route a key may call, by method and path below the base path (`{…}` is one segment), with the
/// scope it needs. Anything else is refused to every key: signing in, Settings, the keys themselves, Intelligence,
/// and the parts of Admin that change the server's own setup or need the owner's browser.
const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/api/v2/home", "library:read"),
    ("GET", "/api/v2/books", "library:read"),
    ("GET", "/api/v2/books/{id}", "library:read"),
    ("GET", "/api/v2/books/{id}/cover", "library:read"),
    ("GET", "/api/v2/books/{id}/detail", "library:read"),
    ("GET", "/api/v2/books/{id}/next-issue", "library:read"),
    ("GET", "/api/v2/series", "library:read"),
    ("GET", "/api/v2/series/{id}", "library:read"),
    ("GET", "/api/v2/authors", "library:read"),
    ("GET", "/api/v2/authors/{id}", "library:read"),
    ("GET", "/api/v2/search", "library:read"),
    ("GET", "/api/v2/books/{id}/notes", "notes:read"),
    ("GET", "/api/v2/books/{id}/bookmarks", "notes:read"),
    ("GET", "/api/v2/notebook", "notes:read"),
    ("GET", "/api/v2/notes/search", "notes:read"),
    ("GET", "/api/v2/highlights", "notes:read"),
    ("GET", "/api/v2/highlights/export", "notes:read"),
    ("GET", "/api/v2/notes/{note}/revisions", "notes:read"),
    ("POST", "/api/v2/books/{id}/notes", "notes:write"),
    ("PATCH", "/api/v2/notes/{note}", "notes:write"),
    ("DELETE", "/api/v2/notes/{note}", "notes:write"),
    ("POST", "/api/v2/books/{id}/bookmarks", "notes:write"),
    ("DELETE", "/api/v2/bookmarks/{bookmark}", "notes:write"),
    ("GET", "/api/v2/editions/{edition}/progress", "progress:read"),
    ("GET", "/api/v2/me/stats", "progress:read"),
    ("GET", "/api/v2/admin/overview", "admin"),
    ("GET", "/api/v2/admin/readers", "admin"),
    ("GET", "/api/v2/admin/readers/{id}/permissions", "admin"),
    ("GET", "/api/v2/admin/settings", "admin"),
    ("GET", "/api/v2/admin/feedback", "admin"),
    ("GET", "/api/v2/admin/jobs", "admin"),
    ("GET", "/api/v2/admin/libraries", "admin"),
    ("GET", "/api/v2/admin/intelligence", "admin"),
    ("GET", "/api/v2/admin/intelligence/usage", "admin"),
    ("GET", "/api/v2/admin/home", "admin"),
    ("GET", "/api/v2/admin/agent-runtime", "admin"),
    ("PUT", "/api/v2/admin/readers/{id}/permissions", "admin"),
    ("PUT", "/api/v2/admin/settings", "admin"),
    ("PUT", "/api/v2/admin/home", "admin"),
    ("PUT", "/api/v2/admin/libraries/order", "admin"),
    ("PUT", "/api/v2/admin/libraries/{id}", "admin"),
    ("PATCH", "/api/v2/admin/feedback/{id}", "admin"),
    ("POST", "/api/v2/admin/feedback/{id}/reply", "admin"),
    ("POST", "/api/v2/admin/jobs/backup", "admin"),
    ("POST", "/api/v2/admin/jobs/{id}/{action}", "admin"),
    ("POST", "/api/v2/admin/home/dates", "admin"),
    ("DELETE", "/api/v2/admin/home/dates/{id}", "admin"),
];

/// `ApiRoutes.scopeFor`: the scope `method` on `path` (below the base path, as sent) needs, or `None` when no key may
/// call it. `HEAD` is read as `GET`. The first rule that matches decides.
pub fn scope_for(method: &str, path: &str) -> Option<&'static str> {
    let matches = |pattern: &str| {
        let (mut want, mut got) = (pattern.split('/'), path.split('/'));
        loop {
            match (want.next(), got.next()) {
                (None, None) => return true,
                (Some(w), Some(g)) if w.starts_with('{') && !g.is_empty() => {}
                (Some(w), Some(g)) if w == g => {}
                _ => return false,
            }
        }
    };
    ROUTES
        .iter()
        .find(|(m, pattern, _)| (*m == method || (method == "HEAD" && *m == "GET")) && matches(pattern))
        .map(|(_, _, scope)| *scope)
}

/// `ApiKeyAccess`: a request proven by a script's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub id: String,
    /// The reader the key acts as; `None` for the owner's key.
    pub principal: Option<String>,
    pub scopes: Vec<String>,
    /// The libraries the key is limited to; `None` for all the reader's.
    pub libraries: Option<Vec<String>>,
}

impl Access {
    /// Whether the key may call a route that needs `scope`, or `false` for one no key may call.
    pub fn may(&self, scope: Option<&str>) -> bool {
        scope.is_some_and(|scope| self.scopes.iter().any(|s| s == scope))
    }

    /// Kotlin's `ownerKey()`: the owner's key with the admin scope, which acts as the owner in Admin.
    pub fn owner(&self) -> bool {
        self.principal.is_none() && self.scopes.iter().any(|s| s == "admin")
    }
}

/// `ApiKeys.authenticate`: the key behind `token` when it is live (not revoked, not expired, and a reader's key only
/// while that reader is active in `connection`, the library served), else `None`. With `touch`, its last use is
/// written at most once a minute.
pub fn authenticate(
    db: &Connection,
    token: &str,
    connection: Option<&str>,
    now: i64,
    touch: bool,
) -> Result<Option<Access>> {
    if !token_shaped(token) {
        return Ok(None);
    }
    let digest = verifier(token);
    let row = db
        .query_row(
            "SELECT k.id, k.principal_id, k.verifier, k.scopes, k.libraries, k.last_used_at FROM api_key k
             LEFT JOIN library_reader r ON r.id=k.principal_id
             WHERE k.verifier=? AND k.kind='script' AND k.revoked_at IS NULL AND (k.expires_at IS NULL OR k.expires_at>?)
               AND (k.principal_id IS NULL OR (r.active=1 AND r.connection_id IS ?))",
            params![digest.as_slice(), now, connection],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, principal, stored, scopes, libraries, last_used)) = row else {
        return Ok(None);
    };
    // A reader's key needs a library to act in; the owner's key works without one.
    if !wordperch_crypto::tokens::verifier_matches(token, &stored) || (principal.is_some() && connection.is_none()) {
        return Ok(None);
    }
    if touch && now - last_used.unwrap_or(0) >= 60 {
        db.execute("UPDATE api_key SET last_used_at=? WHERE id=?", params![now, id])?;
    }
    let libraries = libraries
        .map(|l| serde_json::from_str(&l))
        .transpose()
        .map_err(|_| Error::Internal("a key's libraries are not a list"))?;
    Ok(Some(Access {
        id,
        principal,
        scopes: scopes
            .split(' ')
            .filter(|s| SCOPES.contains(s))
            .map(str::to_owned)
            .collect(),
        libraries,
    }))
}

/// `ApiKeys.logUse`: one request a key made and the status it got (the method cut to 10 characters, the path to
/// 300), and uses older than 90 days let go.
pub fn log_use(db: &Connection, access: &Access, method: &str, path: &str, status: u16, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO api_key_use(key_id,principal_id,method,path,status,at) VALUES(?,?,?,?,?,?)",
        params![
            access.id,
            access.principal,
            kotlin::take(method, 10),
            kotlin::take(path, 300),
            status,
            now
        ],
    )?;
    db.execute(
        "DELETE FROM api_key_use WHERE key_id=? AND at<?",
        params![access.id, now - KEEP_USES_SECONDS],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bearer_key_is_read_as_kotlin_reads_it() {
        let key = format!("wpk_{}", "A".repeat(43));
        assert_eq!(bearer(&format!("Bearer {key}")), Some(key.as_str()));
        assert_eq!(bearer(&format!("bEARER  {key} ")), Some(key.as_str()));
        assert_eq!(bearer(&format!("Bearer {key}{}", " ".repeat(160))), None);
        assert_eq!(bearer(&format!("Bearer wpk_{}", "A".repeat(42))), None);
        assert_eq!(bearer(&format!("Bearer wpa_{}", "A".repeat(43))), None);
        assert_eq!(bearer(&format!("Basic {key}")), None);
        assert_eq!(bearer("Bear"), None);
        assert!(token_shaped(&key));
        assert!(!token_shaped(&"A".repeat(43)));
    }

    #[test]
    fn a_route_needs_the_scope_kotlin_lists() {
        assert_eq!(scope_for("GET", "/api/v2/books"), Some("library:read"));
        assert_eq!(scope_for("HEAD", "/api/v2/books/b-1/cover"), Some("library:read"));
        assert_eq!(scope_for("GET", "/api/v2/books/%2F/notes"), Some("notes:read"));
        assert_eq!(scope_for("POST", "/api/v2/books/b/notes"), Some("notes:write"));
        assert_eq!(scope_for("PATCH", "/api/v2/admin/feedback/f"), Some("admin"));
        assert_eq!(scope_for("POST", "/api/v2/admin/jobs/j/cancel"), Some("admin"));
        assert_eq!(scope_for("POST", "/api/v2/admin/jobs/backup"), Some("admin"));
        assert_eq!(scope_for("GET", "/api/v2/books/"), None);
        assert_eq!(scope_for("GET", "/api/v2/books//cover"), None);
        assert_eq!(scope_for("GET", "/api/v2/me/keys"), None);
        assert_eq!(scope_for("get", "/api/v2/books"), None);
        assert_eq!(scope_for("POST", "/api/v2/books"), None);
        assert_eq!(scope_for("GET", "/health/live"), None);
        let owner = Access {
            id: "k".into(),
            principal: None,
            scopes: vec!["admin".into()],
            libraries: None,
        };
        assert!(owner.owner() && owner.may(Some("admin")) && !owner.may(Some("library:read")) && !owner.may(None));
    }
}

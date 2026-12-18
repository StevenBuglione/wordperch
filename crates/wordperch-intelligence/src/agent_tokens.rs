//! Tokens a reader makes for their own AI agents over MCP (Kotlin `library/AgentTokens.kt`): listing with each
//! token's latest activity, making one (shown once, kept as its SHA-256 verifier), letting it make changes, and
//! revoking it. `/mcp` itself checks them elsewhere.

use std::collections::HashMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

pub const MAX_ACTIVE: i64 = 10;
const RECENT: i64 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub tool: String,
    pub book_id: Option<String>,
    pub summary: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub allow_changes: bool,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub changes: i64,
    pub recent: Vec<Activity>,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub tokens: Vec<Token>,
}

/// A new token: `secret` is shown this once and never stored.
#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub token: Token,
    pub secret: String,
}

/// `AgentTokenInput`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub label: String,
    #[serde(default)]
    pub allow_changes: bool,
}

/// `AgentTokenChange`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub allow_changes: bool,
}

/// The reader's tokens, unrevoked first and newest first, each with its latest ten things done.
pub fn list(db: &Connection, principal: &str) -> Result<List> {
    let mut recent: HashMap<String, Vec<Activity>> = HashMap::new();
    let mut statement = db.prepare(
        "SELECT token_id, tool, book_id, summary, at FROM (
            SELECT a.*, ROW_NUMBER() OVER (PARTITION BY token_id ORDER BY at DESC, id DESC) AS n
            FROM agent_activity a WHERE principal_id=?
        ) WHERE n<=? ORDER BY at DESC, id DESC",
    )?;
    let mut rows = statement.query(params![principal, RECENT])?;
    while let Some(row) = rows.next()? {
        recent.entry(row.get(0)?).or_default().push(Activity {
            tool: row.get(1)?,
            book_id: row.get(2)?,
            summary: row.get(3)?,
            at: row.get(4)?,
        });
    }
    let mut statement = db.prepare(
        "SELECT t.id, t.label, t.hint, t.allow_changes, t.created_at, t.last_used_at, t.revoked_at,
            (SELECT COUNT(*) FROM agent_activity a WHERE a.token_id=t.id AND a.chars=0)
        FROM api_key t WHERE t.kind='agent' AND t.principal_id=?
        ORDER BY t.revoked_at IS NOT NULL, t.created_at DESC, t.id",
    )?;
    let tokens = statement
        .query_map([principal], |row| {
            let id: String = row.get(0)?;
            Ok(Token {
                recent: recent.get(&id).cloned().unwrap_or_default(),
                id,
                label: row.get(1)?,
                hint: row.get(2)?,
                allow_changes: row.get::<_, i64>(3)? == 1,
                created_at: row.get(4)?,
                last_used_at: row.get(5)?,
                revoked_at: row.get(6)?,
                changes: row.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(List { tokens })
}

fn listed(db: &Connection, principal: &str, id: &str) -> Result<Token> {
    list(db, principal)?
        .tokens
        .into_iter()
        .find(|t| t.id == id)
        .ok_or(Error::Internal(
            "Collection contains no element matching the predicate.",
        ))
}

/// `AgentTokens.create`: a label of 1 to 60 characters with no control characters, at most ten unrevoked tokens.
pub fn create(db: &Connection, principal: &str, label: &str, allow_changes: bool, now: i64) -> Result<Created> {
    let name = kotlin::trim(label);
    if name.is_empty() || kotlin::utf16_len(name) > 60 || name.chars().any(kotlin::is_iso_control) {
        return Err(Error::Failure("invalid_agent_token"));
    }
    let active: i64 = db.query_row(
        "SELECT COUNT(*) FROM api_key WHERE kind='agent' AND principal_id=? AND revoked_at IS NULL",
        [principal],
        |row| row.get(0),
    )?;
    if active >= MAX_ACTIVE {
        return Err(Error::Failure("agent_token_limit"));
    }
    let id = wordperch_accounts::uuid()?;
    let secret = wordperch_crypto::tokens::prefixed_secret(wordperch_crypto::tokens::AGENT_TOKEN_PREFIX)
        .map_err(|e| Error::Random(e.to_string()))?;
    let hint = &secret[secret.len() - 4..];
    db.execute(
        "INSERT INTO api_key(id,principal_id,kind,label,hint,verifier,allow_changes,created_at) VALUES(?,?,'agent',?,?,?,?,?)",
        params![
            id,
            principal,
            name,
            hint,
            wordperch_crypto::tokens::verifier(&secret).as_slice(),
            i64::from(allow_changes),
            now
        ],
    )?;
    Ok(Created {
        token: listed(db, principal, &id)?,
        secret,
    })
}

/// Turns "Allow changes" on or off for an unrevoked token.
pub fn allow_changes(db: &Connection, principal: &str, id: &str, allow: bool) -> Result<Token> {
    let changed = db.execute(
        "UPDATE api_key SET allow_changes=? WHERE kind='agent' AND id=? AND principal_id=? AND revoked_at IS NULL",
        params![i64::from(allow), id, principal],
    )?;
    if changed == 0 {
        return Err(Error::Failure("agent_token_not_found"));
    }
    listed(db, principal, id)
}

/// Revokes a token; revoking one already revoked changes nothing.
pub fn revoke(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
    let changed = db.execute(
        "UPDATE api_key SET revoked_at=? WHERE kind='agent' AND id=? AND principal_id=? AND revoked_at IS NULL",
        params![now, id, principal],
    )?;
    if changed == 0 {
        let known = db
            .prepare("SELECT 1 FROM api_key WHERE kind='agent' AND id=? AND principal_id=?")?
            .exists(params![id, principal])?;
        if !known {
            return Err(Error::Failure("agent_token_not_found"));
        }
    }
    Ok(())
}

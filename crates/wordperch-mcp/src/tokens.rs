//! A reader's own agent tokens as `/mcp` reads them (Kotlin `library/AgentTokens.kt`): finding the reader a token
//! opens, recording what an agent did, and how much book text a token quoted. Settings makes, lists and revokes them
//! (`wordperch_intelligence::agent_tokens`), with the same verifier.

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::Result;
use wordperch_crypto::tokens::{AGENT_TOKEN_PREFIX, TURN_TOKEN_PREFIX, verifier, verifier_matches};
use wordperch_domain::kotlin;

/// A reader proven by one of their agent tokens (`AgentAccess`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentAccess {
    pub principal: String,
    /// The token's row.
    pub token: String,
    pub allow_changes: bool,
    pub label: String,
    /// False while the server's owner has AI turned off for the reader.
    pub permitted: bool,
}

/// Whether `secret` is `prefix` and 43 characters of unpadded base64url (`AgentTokens.TOKEN`, `TurnTokens.TOKEN`).
fn shaped(secret: &str, prefix: &str) -> bool {
    secret.strip_prefix(prefix).is_some_and(|rest| {
        rest.len() == 43
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

/// The token in a `Bearer` `Authorization` value when it is `prefix`'s in form (`bearer`): at most 200 characters,
/// `Bearer ` in any case, then the token, trimmed.
fn bearer<'a>(header: &'a str, prefix: &str) -> Option<&'a str> {
    if kotlin::utf16_len(header) > 200 || !header.get(..7).is_some_and(|b| b.eq_ignore_ascii_case("Bearer ")) {
        return None;
    }
    Some(kotlin::trim(&header[7..])).filter(|t| shaped(t, prefix))
}

/// `AgentTokens.bearer`.
pub fn agent_bearer(header: &str) -> Option<&str> {
    bearer(header, AGENT_TOKEN_PREFIX)
}

/// `TurnTokens.bearer`.
pub fn turn_bearer(header: &str) -> Option<&str> {
    bearer(header, TURN_TOKEN_PREFIX)
}

/// Whether `secret` is a turn token in form.
pub fn turn_shaped(secret: &str) -> bool {
    shaped(secret, TURN_TOKEN_PREFIX)
}

/// `AgentTokens.authenticate`: the reader and token a valid, unrevoked token belongs to, for an active reader of
/// `connection`; use is recorded at most once a minute. Run in a write transaction, as Kotlin's is.
pub fn authenticate(db: &Connection, token: &str, connection: &str, now: i64) -> Result<Option<AgentAccess>> {
    let digest = verifier(token);
    let row = db
        .query_row(
            "SELECT t.id, t.principal_id, t.verifier, t.last_used_at, t.allow_changes, t.label FROM api_key t
             JOIN library_reader r ON r.id=t.principal_id
             WHERE t.verifier=? AND t.kind='agent' AND t.revoked_at IS NULL AND r.active=1 AND r.connection_id=?",
            params![digest.as_slice(), connection],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    r.get::<_, String>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, principal, stored, last, allow, label)) = row else {
        return Ok(None);
    };
    if !verifier_matches(token, &stored) {
        return Ok(None);
    }
    if now - last >= 60 {
        db.execute("UPDATE api_key SET last_used_at=? WHERE id=?", params![now, id])?;
    }
    // The owner can turn AI off for a reader; their agents stop with it, though the token stays.
    let permitted = wordperch_accounts::permissions::read(db, &principal)?.intelligence;
    Ok(Some(AgentAccess {
        principal,
        token: id,
        allow_changes: allow == 1,
        label,
        permitted,
    }))
}

/// `AgentTokens.log`: what an agent did. `chars` counts quoted book text; a change records none.
pub fn log(
    db: &Connection,
    access: &AgentAccess,
    tool: &str,
    book: Option<&str>,
    summary: &str,
    chars: i32,
    now: i64,
) -> Result<()> {
    db.execute(
        "INSERT INTO agent_activity(principal_id,token_id,tool,book_id,summary,chars,at) VALUES(?,?,?,?,?,?,?)",
        params![
            access.principal,
            access.token,
            tool,
            book,
            kotlin::take(summary, 300),
            chars,
            now
        ],
    )?;
    Ok(())
}

/// `AgentTokens.quoted`: book text the token quoted from `book` since `since`.
pub fn quoted(db: &Connection, token: &str, book: &str, since: i64) -> Result<i32> {
    let total: i64 = db.query_row(
        "SELECT COALESCE(SUM(chars),0) FROM agent_activity WHERE token_id=? AND book_id=? AND at>=?",
        params![token, book, since],
        |r| r.get(0),
    )?;
    // `ResultSet.getInt` narrows as the JVM does.
    #[allow(clippy::cast_possible_truncation)]
    Ok(total as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bearer_tokens_as_kotlin_does() {
        let token = format!("wpa_{}", "A".repeat(43));
        assert_eq!(agent_bearer(&format!("bearer  {token} ")), Some(token.as_str()));
        assert_eq!(agent_bearer(&format!("Bearer {token}x")), None);
        assert_eq!(agent_bearer(&format!("Basic {token}")), None);
        assert_eq!(turn_bearer(&format!("Bearer {token}")), None);
        assert_eq!(agent_bearer(&format!("Bearer {token}{}", " ".repeat(200))), None);
    }
}

mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::numeric::Wrap as _;
use wordperch_core::utf16;
use wordperch_crypto::tokens::{AGENT_TOKEN_PREFIX, TURN_TOKEN_PREFIX, verifier, verifier_matches};
use wordperch_mcp_api::tokens::{Activity, Holder, shaped};
pub use wordperch_mcp_api::tokens::{AgentAccess, turn_shaped};
use wordperch_store::Result;

fn bearer<'a>(header: &'a str, prefix: &str) -> Option<&'a str> {
    if utf16::utf16_len(header) > 200 || !header.get(..7).is_some_and(|b| b.eq_ignore_ascii_case("Bearer ")) {
        return None;
    }
    Some(utf16::trim(&header[7..])).filter(|t| shaped(t, prefix))
}

pub fn agent_bearer(header: &str) -> Option<&str> {
    bearer(header, AGENT_TOKEN_PREFIX)
}

pub fn turn_bearer(header: &str) -> Option<&str> {
    bearer(header, TURN_TOKEN_PREFIX)
}

pub fn authenticate(
    db: &Connection,
    token: &str,
    now: i64,
    holder: impl FnOnce(&str) -> Result<Holder>,
) -> Result<Option<AgentAccess>> {
    let digest = verifier(token);
    let row = db
        .query_row(
            "SELECT id, principal_id, verifier, last_used_at, allow_changes, label FROM api_key
             WHERE verifier=? AND kind='agent' AND revoked_at IS NULL AND principal_id IS NOT NULL",
            [digest.as_slice()],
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
    let holder = holder(&principal)?;
    if holder == Holder::Gone {
        return Ok(None);
    }
    if now - last >= 60 {
        db.execute("UPDATE api_key SET last_used_at=? WHERE id=?", params![now, id])?;
    }
    Ok(Some(AgentAccess {
        principal,
        token: id,
        allow_changes: allow == 1,
        label,
        permitted: holder == Holder::Allowed,
    }))
}

pub fn log(db: &Connection, access: &AgentAccess, activity: Activity<'_>, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO agent_activity(principal_id,token_id,tool,book_id,summary,chars,at) VALUES(?,?,?,?,?,?,?)",
        params![
            access.principal,
            access.token,
            activity.tool,
            activity.book,
            utf16::take(activity.summary, 300),
            activity.chars,
            now
        ],
    )?;
    Ok(())
}

pub fn quoted(db: &Connection, token: &str, book: &str, since: i64) -> Result<i32> {
    let total: i64 = db.query_row(
        "SELECT COALESCE(SUM(chars),0) FROM agent_activity WHERE token_id=? AND book_id=? AND at>=?",
        params![token, book, since],
        |r| r.get(0),
    )?;
    Ok(total.wrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bearer_tokens_in_their_shape() {
        let token = format!("wpa_{}", "A".repeat(43));
        assert_eq!(agent_bearer(&format!("bearer  {token} ")), Some(token.as_str()));
        assert_eq!(agent_bearer(&format!("Bearer {token}x")), None);
        assert_eq!(agent_bearer(&format!("Basic {token}")), None);
        assert_eq!(turn_bearer(&format!("Bearer {token}")), None);
        assert_eq!(agent_bearer(&format!("Bearer {token}{}", " ".repeat(200))), None);
    }
}

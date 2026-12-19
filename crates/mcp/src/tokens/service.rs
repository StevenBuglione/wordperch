use super::{AgentAccess, Connection, Result};
use wordperch_store::Sqlite;

impl wordperch_mcp_api::tokens::Tokens<Sqlite> for crate::Mcp {
    #[inline]
    fn agent_bearer(header: &str) -> Option<&str> {
        super::agent_bearer(header)
    }

    #[inline]
    fn turn_bearer(header: &str) -> Option<&str> {
        super::turn_bearer(header)
    }

    #[inline]
    fn authenticate(
        db: &Connection,
        token: &str,
        connection: &str,
        now: i64,
        permitted: impl FnOnce(&str) -> Result<bool>,
    ) -> Result<Option<AgentAccess>> {
        super::authenticate(db, token, connection, now, permitted)
    }

    #[inline]
    fn log(
        db: &Connection,
        access: &AgentAccess,
        tool: &str,
        book: Option<&str>,
        summary: &str,
        chars: i32,
        now: i64,
    ) -> Result<()> {
        super::log(db, access, tool, book, summary, chars, now)
    }

    #[inline]
    fn quoted(db: &Connection, token: &str, book: &str, since: i64) -> Result<i32> {
        super::quoted(db, token, book, since)
    }
}

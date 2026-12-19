use rusqlite::Connection;
use wordperch_intelligence_api::agent_tokens::Created;
use wordperch_intelligence_api::agent_tokens::List;
use wordperch_intelligence_api::agent_tokens::Token;
use wordperch_store::Result;

impl wordperch_intelligence_api::agent_tokens::AgentTokensCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn allow_changes(db: &Connection, principal: &str, id: &str, allow: bool) -> Result<Token> {
        crate::agent_tokens::allow_changes(db, principal, id, allow)
    }
    #[inline]
    fn create(db: &Connection, principal: &str, label: &str, allow_changes: bool, now: i64) -> Result<Created> {
        crate::agent_tokens::create(db, principal, label, allow_changes, now)
    }
    #[inline]
    fn list(db: &Connection, principal: &str) -> Result<List> {
        crate::agent_tokens::list(db, principal)
    }
    #[inline]
    fn revoke(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
        crate::agent_tokens::revoke(db, principal, id, now)
    }
}

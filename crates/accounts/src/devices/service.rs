use super::{Agent, Arrival, Connection, Described, Result, Session, SignedIn, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::devices::Devices<Sqlite> for crate::Accounts {
    #[inline]
    fn describe(agent: Agent<'_>) -> Described {
        super::describe(agent)
    }

    #[inline]
    fn arrived(
        tx: &Transaction<'_>,
        token: &str,
        replaced: Option<&str>,
        described: &Described,
        now: i64,
    ) -> Result<Option<Arrival>> {
        super::arrived(tx, token, replaced, described, now)
    }

    #[inline]
    fn due(db: &Connection, token: &str, television: bool, now: i64) -> Result<bool> {
        super::due(db, token, television, now)
    }

    #[inline]
    fn active(tx: &Transaction<'_>, token: &str, television: bool, described: &Described, now: i64) -> Result<()> {
        super::active(tx, token, television, described, now)
    }

    #[inline]
    fn list(db: &Connection, principal: &str, current: Option<&[u8; 32]>, now: i64) -> Result<Vec<SignedIn>> {
        super::list(db, principal, current, now)
    }

    #[inline]
    fn id_of(db: &Connection, session: &[u8; 32]) -> Result<Option<String>> {
        super::id_of(db, session)
    }

    #[inline]
    fn name_of(db: &Connection, session: &[u8; 32]) -> Result<Option<String>> {
        super::name_of(db, session)
    }

    #[inline]
    fn session_of(db: &Connection, principal: &str, id: &str, now: i64) -> Result<Option<[u8; 32]>> {
        super::session_of(db, principal, id, now)
    }

    #[inline]
    fn rename(tx: &Transaction<'_>, principal: &str, id: &str, name: &str, now: i64) -> Result<()> {
        super::rename(tx, principal, id, name, now)
    }

    #[inline]
    fn end(tx: &Transaction<'_>, principal: &str, id: &str, now: i64) -> Result<Option<[u8; 32]>> {
        super::end(tx, principal, id, now)
    }

    #[inline]
    fn end_others(tx: &Transaction<'_>, principal: &str, keep: &[u8; 32], now: i64) -> Result<Vec<[u8; 32]>> {
        super::end_others(tx, principal, keep, now)
    }

    #[inline]
    fn session(db: &Connection, token: &str, now: i64) -> Result<Session> {
        super::session(db, token, now)
    }
}

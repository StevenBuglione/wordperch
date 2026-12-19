use super::{Access, Command, Connection, Owner, Reply, Result, Sender, Snapshot, Start, Text};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::shared::Shared<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn web_access(db: &Connection, edition: &str, web: &[u8], now_ms: i64) -> Result<Option<Access>> {
        super::web_access(db, edition, web, now_ms)
    }

    #[inline]
    fn tv_access(db: &Connection, verifier: &[u8], now_ms: i64) -> Result<Option<Access>> {
        super::tv_access(db, verifier, now_ms)
    }

    #[inline]
    fn snapshot(db: &Connection, access: &Access, now_ms: i64, boot: &str) -> Result<Snapshot> {
        super::snapshot(db, access, now_ms, boot)
    }

    #[inline]
    fn start(db: &Connection, owner: Owner<'_>, request: &Start<'_>, now_ms: i64, boot: &str) -> Result<Snapshot> {
        super::start(db, owner, request, now_ms, boot)
    }

    #[inline]
    fn stop(db: &Connection, edition: &str, web: &[u8], now_ms: i64, boot: &str) -> Result<()> {
        super::stop(db, edition, web, now_ms, boot)
    }

    #[inline]
    fn text(db: &Connection, access: &Access, href: &str) -> Result<Text> {
        super::text(db, access, href)
    }

    #[inline]
    fn command(db: &Connection, sender: Sender<'_>, command: &Command, now_ms: i64, boot: &str) -> Result<Reply> {
        super::command(db, sender, command, now_ms, boot)
    }
}

use super::{Change, Connection, Delivery, Due, EventRow, Input, Options, Outcome, Record, Result, Target, View};
use wordperch_store::Sqlite;

impl wordperch_notify_api::automations::Automations<Sqlite> for crate::Notify {
    #[inline]
    fn record(db: &Connection, id: &str) -> Result<Option<Record>> {
        super::record(db, id)
    }

    #[inline]
    fn own(db: &Connection, principal: &str, id: &str) -> Result<Record> {
        super::own(db, principal, id)
    }

    #[inline]
    fn list(db: &Connection, principal: &str) -> Result<Vec<View>> {
        super::list(db, principal)
    }

    #[inline]
    fn view(db: &Connection, principal: &str, id: &str) -> Result<View> {
        super::view(db, principal, id)
    }

    #[inline]
    fn built_in_targets(options: &Options, vault_ready: bool) -> Vec<Target> {
        super::built_in_targets(options, vault_ready)
    }

    #[inline]
    fn create(
        db: &Connection,
        principal: &str,
        input: &Input,
        options: &Options,
        hooks: &[Target],
        now: i64,
    ) -> Result<Record> {
        super::create(db, principal, input, options, hooks, now)
    }

    #[inline]
    fn seal(db: &Connection, aead: &wordperch_crypto::tink::Aead, record: &Record, secret: &str) -> Result<()> {
        super::seal(db, aead, record, secret)
    }

    #[inline]
    fn secret(db: &Connection, aead: &wordperch_crypto::tink::Aead, record: &Record) -> Result<Option<String>> {
        super::secret(db, aead, record)
    }

    #[inline]
    fn readwise_token(token: Option<&str>) -> Result<String> {
        super::readwise_token(token)
    }

    #[inline]
    fn change(db: &Connection, record: &Record, change: &Change, hooks: &[Target], now: i64) -> Result<()> {
        super::change(db, record, change, hooks, now)
    }

    #[inline]
    fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
        super::delete(db, principal, id)
    }

    #[inline]
    fn retry(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
        super::retry(db, principal, id, now)
    }

    #[inline]
    fn deliveries(db: &Connection, principal: &str, id: &str) -> Result<Vec<Delivery>> {
        super::deliveries(db, principal, id)
    }

    #[inline]
    fn prune(db: &Connection) -> Result<()> {
        super::prune(db)
    }

    #[inline]
    fn due(db: &Connection, now: i64, limit: i64, hooks: bool) -> Result<Vec<Due>> {
        super::due(db, now, limit, hooks)
    }

    #[inline]
    fn event_row(db: &Connection, id: &str) -> Result<Option<EventRow>> {
        super::event_row(db, id)
    }

    #[inline]
    fn jitter() -> f64 {
        super::jitter()
    }

    #[inline]
    fn finish(db: &Connection, item: &Due, outcome: &Outcome, now: i64, jitter: f64) -> Result<()> {
        super::finish(db, item, outcome, now, jitter)
    }
}

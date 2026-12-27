use super::{Connection, Event, Hook, Hooks, Outcome, Record, Result, Target};
use wordperch_store::Sqlite;

impl wordperch_notify_api::hooks::HooksCalls<Sqlite> for crate::Notify {
    #[inline]
    fn record_chosen(db: &Connection, record: &Record) -> Result<bool> {
        super::record_chosen(db, record)
    }

    #[inline]
    fn targets(db: &Connection, principal: &str, running: &[Hook]) -> Result<Vec<Target>> {
        super::targets(db, principal, running)
    }

    #[inline]
    fn deliver(
        hooks: &impl Hooks,
        chosen: bool,
        record: &Record,
        event: &Event,
    ) -> impl ::core::future::Future<Output = Outcome> + Send {
        super::deliver(hooks, chosen, record, event)
    }

    #[inline]
    fn test(
        hooks: &impl Hooks,
        chosen: bool,
        record: &Record,
        now: i64,
        language: wordperch_core::language::Language,
    ) -> impl ::core::future::Future<Output = Result<Outcome>> + Send {
        super::test(hooks, chosen, record, now, language)
    }
}

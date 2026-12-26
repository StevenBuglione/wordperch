use crate::returning;
use rusqlite::Connection;
use serde_json::Value;
use wordperch_intelligence_api::config::Config;
use wordperch_intelligence_api::returning::{Made, ReturningCalls, Seen, Whose};
use wordperch_intelligence_api::rules::ahead::Ahead;
use wordperch_intelligence_api::rules::ask::AskAnswer;
use wordperch_intelligence_api::rules::numbers::Numbers;
use wordperch_intelligence_api::rules::returning::{Cited, Page, Spot, Told};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::voice::Place;
use wordperch_store::{Result, Sqlite};

impl ReturningCalls<Sqlite, crate::Intelligence> for crate::Intelligence {
    #[inline]
    fn seen<C: Config<Sqlite>>(db: &Connection, whose: Whose<'_>) -> Result<Seen> {
        returning::seen::<C>(db, whose)
    }
    #[inline]
    fn whole<C: Config<Sqlite>>(db: &Connection, whose: Whose<'_>) -> Result<bool> {
        returning::whole::<C>(db, whose)
    }
    #[inline]
    fn sentence<C: Config<Sqlite>>(db: &Connection, whose: Whose<'_>) -> Result<Option<String>> {
        returning::sentence::<C>(db, whose)
    }
    #[inline]
    fn aloud<C: Config<Sqlite>>(db: &Connection, whose: Whose<'_>, place: &Place) -> Result<Option<String>> {
        returning::aloud::<C>(db, whose, place)
    }
    #[inline]
    fn later(db: &Connection, edition: &str, limit: &Scope) -> Result<Ahead> {
        returning::later(db, edition, limit)
    }
    #[inline]
    fn judged(limit: &Scope, numbers: &Numbers<'_>, ahead: &Ahead, title: &str, answer: &Value) -> Option<Page<Spot>> {
        returning::judged(limit, numbers, ahead, title, answer)
    }
    #[inline]
    fn standing(about: AskAnswer, limit: &Scope, ahead: &Ahead) -> Option<AskAnswer> {
        returning::standing(about, limit, ahead)
    }
    #[inline]
    fn allows<C: Config<Sqlite>>(db: &Connection, whose: Whose<'_>, place: &Place) -> Result<bool> {
        returning::allows::<C>(db, whose, place)
    }
    #[inline]
    fn keep<C: Config<Sqlite>>(
        db: &Connection,
        whose: Whose<'_>,
        made: &Made,
        now: i64,
    ) -> Result<Option<Told<Cited>>> {
        returning::keep::<C>(db, whose, made, now)
    }
    #[inline]
    fn forget(db: &Connection, whose: Whose<'_>) -> Result<()> {
        returning::forget(db, whose)
    }
}

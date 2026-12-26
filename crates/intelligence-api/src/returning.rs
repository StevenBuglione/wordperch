use crate::Hosts;
use crate::config::Config;
use crate::rules::ahead::Ahead;
use crate::rules::ask::AskAnswer;
use crate::rules::numbers::Numbers;
use crate::rules::returning::{Ask, Cited, Page, Plain, Spot, Told};
use crate::rules::scope::Scope;
use crate::voice::Place;
use serde_json::Value;
use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stopped {
    pub place: Place,
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub stopped: Option<Stopped>,
    pub limit: Scope,
    pub plain: Plain,
    pub told: Option<Told<Cited>>,
    pub ask: Option<Ask<Cited>>,
    pub outdated: bool,
    pub whole: bool,
    pub asks: bool,
}

impl Seen {
    #[must_use]
    pub fn numbered(self, numbers: &Numbers<'_>) -> Self {
        let stopped = self.stopped.map(|Stopped { place, .. }| {
            let chapter = numbers.at(&place.href, place.offset).map(|chapter| chapter.number);
            Stopped { place, chapter }
        });
        Self {
            stopped,
            plain: self.plain.numbered(&self.limit, numbers),
            told: self.told.map(|told| told.numbered(numbers)),
            ask: self.ask.map(|ask| ask.numbered(numbers)),
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Whose<'a> {
    pub reader: &'a str,
    pub book: &'a str,
    pub edition: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub place: Place,
    pub model: String,
    pub page: Page<Spot>,
}

pub trait ReturningCalls<D: Db, I: Hosts<D>> {
    fn seen<C: Config<D>>(db: &D::Conn, whose: Whose<'_>) -> Result<Seen, D::Failure>;
    fn whole<C: Config<D>>(db: &D::Conn, whose: Whose<'_>) -> Result<bool, D::Failure>;
    fn sentence<C: Config<D>>(db: &D::Conn, whose: Whose<'_>) -> Result<Option<String>, D::Failure>;
    fn aloud<C: Config<D>>(db: &D::Conn, whose: Whose<'_>, place: &Place) -> Result<Option<String>, D::Failure>;
    fn later(db: &D::Conn, edition: &str, limit: &Scope) -> Result<Ahead, D::Failure>;
    fn judged(limit: &Scope, numbers: &Numbers<'_>, ahead: &Ahead, title: &str, answer: &Value) -> Option<Page<Spot>>;
    fn standing(about: AskAnswer, limit: &Scope, ahead: &Ahead) -> Option<AskAnswer>;
    fn allows<C: Config<D>>(db: &D::Conn, whose: Whose<'_>, place: &Place) -> Result<bool, D::Failure>;
    fn keep<C: Config<D>>(
        db: &D::Conn,
        whose: Whose<'_>,
        made: &Made,
        now: i64,
    ) -> Result<Option<Told<Cited>>, D::Failure>;
    fn forget(db: &D::Conn, whose: Whose<'_>) -> Result<(), D::Failure>;
}

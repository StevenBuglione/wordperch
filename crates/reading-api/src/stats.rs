use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::java;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub minutes: i64,
    pub words: i64,
    pub books_finished: i64,
    pub active_days: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    pub days: i64,
    pub longest: i64,
    pub read_today: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Day {
    pub day: i64,
    pub minutes: i64,
    pub chapters: i64,
    pub finished: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookHistory {
    pub book_id: String,
    pub title: String,
    pub started: Option<i64>,
    pub finishes: Vec<i64>,
    pub minutes: i64,
    pub rating: Option<String>,
    pub last_read: Option<i64>,
    pub started_day: Option<i64>,
    pub finish_days: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goals {
    pub books_per_year: Option<i32>,
    pub minutes_per_day: Option<i32>,
    pub revision: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GoalsChange {
    #[serde(default)]
    pub books_per_year: Option<i32>,
    #[serde(default)]
    pub minutes_per_day: Option<i32>,
    #[serde(default)]
    pub revision: i64,
}

impl GoalsChange {
    pub fn valid(&self) -> bool {
        self.books_per_year.is_none_or(|b| (1..=1000).contains(&b))
            && self.minutes_per_day.is_none_or(|m| (1..=1440).contains(&m))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub zone: String,
    pub today: i64,
    pub counting_since: Option<i64>,
    pub counting_since_day: Option<i64>,
    pub week: Period,
    pub month: Period,
    pub year: Period,
    pub streak: Streak,
    pub words_per_minute: Option<i64>,
    pub days: Vec<Day>,
    pub books: Vec<BookHistory>,
    pub goals: Goals,
    pub minutes_today: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FinishChange {
    pub book_id: String,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub to: Option<i64>,
}

impl FinishChange {
    pub fn valid(&self) -> bool {
        (1..=200).contains(&wordperch_core::utf16::utf16_len(&self.book_id)) && (self.at.is_some() || self.to.is_some())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visits {
    pub last: Option<i64>,
    pub minutes: i64,
    pub finished: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finish<'a> {
    pub at: i64,
    pub place: Option<&'a str>,
}

pub trait StatsCalls<D: Db> {
    fn visits(db: &D::Conn, principal: &str, book: &str, now: i64) -> Result<Visits, D::Failure>;
    fn stats(db: &D::Conn, principal: &str, zone: &java::Zone, now_millis: i64) -> Result<Stats, D::Failure>;
    fn change_finish(db: &D::Conn, principal: &str, change: &FinishChange, now: i64) -> Result<Vec<i64>, D::Failure>;
    fn last_place(db: &D::Conn, principal: &str, book: &str) -> Result<Option<String>, D::Failure>;
    fn read_again(db: &D::Conn, principal: &str, book: &str, since: Finish<'_>) -> Result<bool, D::Failure>;
    fn read_since(db: &D::Conn, millis: i64) -> Result<bool, D::Failure>;
    fn set_goals(db: &D::Conn, principal: &str, change: &GoalsChange, now: i64) -> Result<Goals, D::Failure>;
}

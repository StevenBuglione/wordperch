use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;
use wordperch_creations_api::Creation;
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::{Change, Kept, Language};

pub type Chosen = BTreeMap<String, Value>;

pub mod limits {
    pub const HELPERS: usize = 50;
    pub const MESSAGES: i64 = 3;
    pub const RUNS_A_DAY: i64 = 100;
    pub const RUNS: i64 = 100;
    pub const RUN_DAYS: i64 = 90;
    pub const VERSIONS: i64 = 20;
    pub const NOTED: usize = 2_000;
    pub const FAILURES: i64 = 3;
    pub const LATE: i64 = 3_600;
    pub const RETRY: i64 = 300;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    On,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helper {
    pub id: String,
    pub principal: String,
    pub example: Option<String>,
    pub name: String,
    pub icon: String,
    pub file: String,
    pub chosen: Chosen,
    pub version: i64,
    pub state: State,
    pub on_tv: bool,
    pub messages: i64,
    pub created_at: i64,
    pub changed_at: i64,
}

#[derive(Debug, Clone)]
pub struct New<'a> {
    pub principal: &'a str,
    pub example: Option<&'a str>,
    pub file: &'a str,
    pub chosen: &'a Chosen,
    pub on_tv: bool,
    pub operation: &'a str,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Unreadable,
    TooMany,
    Gone,
    Changed,
    Enough,
}

pub type Allowed<T> = Result<T, Refused>;

#[derive(Debug, Clone, Copy)]
pub enum Edit<'a> {
    Words { file: &'a str, chosen: &'a Chosen },
    Back(i64),
    State(State),
    OnTv(bool),
    Messages(i64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reader {
    pub zone: Option<String>,
    pub language: Option<Language>,
    pub pace: Option<i64>,
    pub offer_closed: bool,
    pub off: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Clock<'a> {
    pub zone: &'a str,
    pub language: Language,
    pub pace: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    Helpers,
    MayOffer,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub helper: String,
    pub principal: String,
    pub rule: String,
    pub nth: i64,
    pub at: i64,
    pub day: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Happened {
    pub seq: i64,
    pub helper: String,
    pub principal: String,
    pub rule: String,
    pub kind: String,
    pub subject: String,
    pub book: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct First {
    pub rule: String,
    pub at: i64,
    pub day: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Run,
    Missed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    Time(Due),
    Event(Happened),
    Press { rule: String, operation: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Ran(Vec<Change>),
    Missed,
    Waiting(String),
    Failed,
}

#[derive(Debug, Clone)]
pub struct Settle<'a> {
    pub helper: &'a str,
    pub principal: &'a str,
    pub version: i64,
    pub cause: &'a Cause,
    pub outcome: Outcome,
    pub took_ms: i64,
    pub now: i64,
    pub wrote: Option<Wrote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    pub entry: String,
    pub book: String,
    pub day: i64,
    pub at: i64,
    pub place: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrote {
    pub page: String,
    pub noted: Noted,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diary {
    pub page: Option<String>,
    pub noted: Vec<Noted>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelved {
    pub shelf: String,
    pub book: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Undone {
    pub left: Vec<String>,
    pub shelved: Vec<Shelved>,
    pub entries: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub body: String,
    pub book: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settled {
    Now {
        run: String,
        message: Option<Message>,
        stopped: bool,
    },
    Before {
        run: String,
    },
    Quiet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Done,
    Nothing,
    Missed,
    Waiting,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undo {
    Nothing,
    Possible,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Because {
    Time,
    Event,
    Press,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    pub version: i64,
    pub rule: String,
    pub because: Because,
    pub day: i64,
    pub at: i64,
    pub ended: Ended,
    pub message: Option<String>,
    pub told: bool,
    pub books: Vec<String>,
    pub undo: Undo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub version: i64,
    pub file: String,
    pub chosen: Chosen,
    pub made_at: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub readers: i64,
    pub helpers: i64,
    pub runs: i64,
    pub took_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Archived {
    pub example: Option<String>,
    pub file: String,
    pub chosen: String,
    pub on: bool,
    pub on_tv: bool,
    pub messages: i64,
    pub lists: BTreeMap<String, Vec<String>>,
}

pub trait Helpers<D: Db> {
    fn examples(language: Language) -> &'static [(&'static str, &'static str)];

    fn named(example: &str, file: &str, chosen: &Chosen, language: Language) -> Option<String>;

    fn first(creation: &Creation, chosen: &Chosen, zone: Option<&str>, now: i64) -> Option<First>;

    fn server_off(db: &D::Conn) -> Result<bool, D::Failure>;

    fn off(db: &D::Conn, principal: &str) -> Result<bool, D::Failure>;

    fn turn_server(db: &D::Conn, off: bool) -> Result<(), D::Failure>;

    fn reader(db: &D::Conn, principal: &str) -> Result<Reader, D::Failure>;

    fn turn_reader(db: &D::Conn, principal: &str, off: bool) -> Result<(), D::Failure>;

    fn close_offer(db: &D::Conn, principal: &str, now: i64) -> Result<(), D::Failure>;

    fn set_clock(db: &D::Conn, principal: &str, clock: &Clock<'_>, now: i64) -> Result<bool, D::Failure>;

    fn door(db: &D::Conn, principal: &str) -> Result<Door, D::Failure>;

    fn list(db: &D::Conn, principal: &str) -> Result<Vec<Helper>, D::Failure>;

    fn one(db: &D::Conn, principal: &str, id: &str) -> Result<Option<Helper>, D::Failure>;

    fn keep(db: &D::Conn, new: &New<'_>) -> Result<Allowed<Helper>, D::Failure>;

    fn edit(db: &D::Conn, principal: &str, id: &str, edit: Edit<'_>, now: i64) -> Result<Allowed<Helper>, D::Failure>;

    fn remove(db: &D::Conn, principal: &str, id: &str) -> Result<bool, D::Failure>;

    fn kept(db: &D::Conn, id: &str) -> Result<Kept, D::Failure>;

    fn diary(kept: &Kept) -> Diary;

    fn leave_page(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Failure>;

    fn due(db: &D::Conn, now: i64, most: usize) -> Result<Vec<Due>, D::Failure>;

    fn happened(db: &D::Conn, now: i64, most: usize) -> Result<Vec<Happened>, D::Failure>;

    fn heard(db: &D::Conn, happened: &Happened) -> Result<(), D::Failure>;

    fn fate(db: &D::Conn, due: &Due, now: i64) -> Result<Fate, D::Failure>;

    fn later(db: &D::Conn, principal: &str, look_at: i64) -> Result<(), D::Failure>;

    fn today(db: &D::Conn, principal: &str, now: i64) -> Result<i64, D::Failure>;

    fn next(db: &D::Conn, id: &str) -> Result<Option<Due>, D::Failure>;

    fn settle(db: &D::Conn, settle: &Settle<'_>) -> Result<Allowed<Settled>, D::Failure>;

    fn runs(db: &D::Conn, principal: &str, id: &str) -> Result<Vec<Run>, D::Failure>;

    fn versions(db: &D::Conn, principal: &str, id: &str) -> Result<Vec<Version>, D::Failure>;

    fn undo(db: &D::Conn, principal: &str, id: &str, run: &str, now: i64) -> Result<Allowed<Undone>, D::Failure>;

    fn usage(db: &D::Conn, since: i64) -> Result<Usage, D::Failure>;

    fn archive(db: &D::Conn, principal: &str) -> Result<Vec<Archived>, D::Failure>;

    fn restore(db: &D::Conn, principal: &str, archived: &[Archived], now: i64) -> Result<usize, D::Failure>;
}

use workspace_hack as _;

pub mod alerts;
pub mod backup;
#[cfg(feature = "contract")]
pub mod contract;
pub mod kinds;
pub mod titles;

use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

pub use kinds::{Kind, Registered};

pub const MAX_ATTEMPTS: i64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    pub subject: String,
    pub principal: Option<String>,
    pub checkpoint: Option<String>,
    pub done: i64,
    pub token: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Share<'a> {
    pub kind: &'a str,
    pub prefix: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pause,
    Resume,
    Cancel,
    Up,
    Down,
}

impl Action {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "cancel" => Self::Cancel,
            "up" => Self::Up,
            "down" => Self::Down,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controlled {
    Done { stop: bool },
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerJob {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub reader: Option<String>,
    pub state: String,
    pub done: i64,
    pub total: Option<i64>,
    pub eta_seconds: Option<i64>,
    pub failure: Option<String>,
    pub advice: Option<String>,
    pub actions: Vec<&'static str>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerJobs {
    pub jobs: Vec<ServerJob>,
}

pub trait Queue<D: Db> {
    fn waiting(db: &D::Conn, share: Share<'_>) -> Result<bool, D::Error>;
    fn under_way(db: &D::Conn) -> Result<bool, D::Error>;
    fn queued(db: &D::Conn) -> Result<u32, D::Error>;
    fn claim(db: &D::Conn, share: Share<'_>, token: &str, now: i64) -> Result<Option<Run>, D::Error>;
    fn report(
        db: &D::Conn,
        run: &Run,
        done: i64,
        total: Option<i64>,
        checkpoint: Option<&str>,
    ) -> Result<bool, D::Error>;
    fn finish(db: &D::Conn, run: &Run, state: &str, failure: Option<&str>, now: i64) -> Result<(), D::Error>;
    fn release(db: &D::Conn, run: &Run) -> Result<(), D::Error>;
    fn recover(db: &D::Conn, now: i64) -> Result<usize, D::Error>;
    fn open_state(db: &D::Conn, kind: &str, subject: &str) -> Result<Option<String>, D::Error>;
    fn submit(db: &D::Conn, job: Submission<'_>, now: i64) -> Result<String, D::Error>;
    fn wants(db: &D::Conn, kind: &str, subject: &str, within: i64, now: i64) -> Result<bool, D::Error>;
    fn submit_unless_finished(
        db: &D::Conn,
        job: Submission<'_>,
        within: i64,
        now: i64,
    ) -> Result<Option<String>, D::Error>;
    fn control(
        db: &D::Conn,
        id: &str,
        action: Action,
        registered: Registered,
        now: i64,
    ) -> Result<Controlled, D::Error>;
    fn prune(db: &D::Conn, now: i64) -> Result<usize, D::Error>;
    fn list(db: &D::Conn, registered: Registered, language: Language, now: i64) -> Result<Vec<ServerJob>, D::Error>;
    fn for_reader(
        db: &D::Conn,
        principal: &str,
        registered: Registered,
        language: Language,
        now: i64,
    ) -> Result<Vec<ServerJob>, D::Error>;
}

#[derive(Debug, Clone, Copy)]
pub struct Submission<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub subject: &'a str,
    pub title: &'a str,
    pub principal: Option<&'a str>,
}

pub trait Backup<D: Db> {
    type Manifest;
    fn run(
        store: &D::Store,
        plan: backup::Plan<'_>,
        progress: &mut dyn FnMut(i64, i64) -> bool,
    ) -> Result<Self::Manifest, backup::Ended>;
    fn list_saved(directory: &std::path::Path) -> Vec<backup::Saved>;
    fn remove(directory: &std::path::Path, name: &str) -> std::io::Result<bool>;
    fn adopt(directory: &std::path::Path, folder: &std::path::Path, made_at: i64) -> std::io::Result<String>;
    fn due(saved: &[backup::Saved], clock: backup::Clock) -> bool;
    fn next_due(saved: &[backup::Saved], from: backup::Clock, offset: &dyn Fn(i64) -> i64) -> i64;
    fn missed_nights(last: i64, now: i64, offset: &dyn Fn(i64) -> i64) -> i64;
}

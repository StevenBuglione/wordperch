use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;

use std::fmt;
use std::io::Write;
use std::path::Path;

use wordperch_core::db::Db;
use wordperch_core::language::Language;

pub const DEVELOPMENT_LASTS: i64 = 24 * 60 * 60 * 1000;
pub const FILE: &str = "telemetry.sqlite3";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    pub since: i64,
    pub until: i64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Collector {
    pub address: String,
    pub sealed_key: Option<Vec<u8>>,
    pub since: i64,
}

impl fmt::Debug for Collector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Collector")
            .field("since", &self.since)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    pub readers: Vec<String>,
    pub threads: Vec<(String, String)>,
}

pub trait Settings<D: Db> {
    fn mode(db: &D::Conn, reader: &str, now: i64) -> Result<Option<Mode>, D::Error>;
    fn modes(db: &D::Conn, now: i64) -> Result<Vec<(String, Mode)>, D::Error>;
    fn turn_on(db: &D::Conn, reader: &str, now: i64) -> Result<Mode, D::Error>;
    fn turn_off(db: &D::Conn, reader: &str) -> Result<bool, D::Error>;
    fn collector(db: &D::Conn) -> Result<Option<Collector>, D::Error>;
    fn keep_collector(db: &D::Conn, collector: &Collector) -> Result<(), D::Error>;
    fn drop_collector(db: &D::Conn) -> Result<bool, D::Error>;
    fn gone(db: &D::Conn, named: &Named) -> Result<Named, D::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub id: i64,
    pub kind: String,
    pub text: String,
    pub severity: String,
    pub count: u32,
    pub first: i64,
    pub last: i64,
    pub reader: Option<String>,
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Before {
    pub at: i64,
    pub text: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    pub problem: Problem,
    pub codes: Vec<(String, u32)>,
    pub places: Vec<String>,
    pub app: Option<String>,
    pub system: Option<String>,
    pub model: Option<String>,
    pub server: String,
    pub before: Vec<Before>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub everyday: u64,
    pub development: u64,
    pub bytes: u64,
    pub oldest: Option<i64>,
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    pub metric: String,
    pub what: String,
    pub count: u64,
    pub failed: u64,
    pub average_ms: u64,
    pub longest_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    pub traces: Vec<Vec<u8>>,
    pub logs: Vec<Vec<u8>>,
    pub metrics: Vec<Vec<u8>>,
}

impl Batch {
    pub fn parts(self) -> impl Iterator<Item = (&'static str, Vec<u8>)> {
        let signal = |path: &'static str, bodies: Vec<Vec<u8>>| bodies.into_iter().map(move |body| (path, body));
        signal("v1/traces", self.traces)
            .chain(signal("v1/logs", self.logs))
            .chain(signal("v1/metrics", self.metrics))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    New,
    Again,
    Full,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erase<'a> {
    Everything,
    Reader(&'a str),
    Development(&'a str),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Gauges {
    pub free: Option<u64>,
    pub queued: Option<u32>,
}

pub trait Records: fmt::Debug + Sized + Send + Sync + 'static {
    type Error: fmt::Display + fmt::Debug + Send;

    fn open(folder: &Path, version: &str) -> Result<Self, Self::Error>;
    fn collect(&self, now: i64, gauges: Gauges) -> Result<Option<Batch>, Self::Error>;
    fn sweep(&self, now: i64) -> Result<(), Self::Error>;
    fn take(&self, device: &str, batch: &str, entries: u32, now: i64) -> Result<Taken, Self::Error>;
    fn problems(&self, reader: Option<&str>, limit: u32, language: Language) -> Result<Vec<Problem>, Self::Error>;
    fn problem(&self, id: i64, language: Language) -> Result<Option<Detail>, Self::Error>;
    fn timings(&self) -> Result<Vec<Timing>, Self::Error>;
    fn held(&self, reader: Option<&str>) -> Result<Held, Self::Error>;
    fn named(&self) -> Result<Named, Self::Error>;
    fn erase(&self, what: Erase<'_>) -> Result<(), Self::Error>;
    fn file(&self, content_of: Option<&str>, only: Option<&str>, out: &mut dyn Write) -> Result<(), Self::Error>;
}

use super::date::Date;
use serde::Deserialize;
use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, Serialize)]
pub struct Theme {
    pub id: &'static str,
    pub title: &'static str,
    pub window: String,
    pub showing: bool,
    pub off: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnerDate {
    pub id: String,
    pub title: String,
    pub starts: String,
    pub ends: String,
    pub words: Vec<String>,
    pub yearly: bool,
    pub off: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    pub books: usize,
    pub sample: Vec<String>,
    pub lead: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub day: String,
    pub source: String,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    pub ai: bool,
    pub ai_available: bool,
    pub frozen: Option<String>,
    pub pinned: Option<String>,
    pub holidays: bool,
    pub themes: Vec<Theme>,
    pub dates: Vec<OwnerDate>,
    pub today: Preview,
    pub tomorrow: Preview,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub ai: Option<bool>,
    #[serde(default)]
    pub frozen: Option<bool>,
    #[serde(default)]
    pub pin: Option<String>,
    #[serde(default)]
    pub turn_off: Option<String>,
    #[serde(default)]
    pub turn_on: Option<String>,
    #[serde(default)]
    pub holidays: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DateInput {
    pub title: String,
    pub starts: String,
    pub ends: String,
    #[serde(default)]
    pub words: Option<Vec<String>>,
    #[serde(default)]
    pub yearly: bool,
}

pub trait Admin<D: Db> {
    fn view(db: &D::Conn, connection: &str, today: Date, now: i64, language: Language) -> Result<Home, D::Failure>;
    fn change(db: &D::Conn, connection: &str, today: Date, change: &Change, now: i64) -> Result<(), D::Failure>;
}

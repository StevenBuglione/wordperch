use crate::recorded::Recording;
use serde::Deserialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

pub fn zip_format() -> String {
    "zip".into()
}

pub const fn yes() -> bool {
    true
}

pub fn word_perch() -> String {
    "WordPerch".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(default = "zip_format")]
    pub format: String,
    #[serde(default = "yes")]
    pub notes: bool,
    #[serde(default = "yes")]
    pub reading: bool,
    #[serde(default = "yes")]
    pub ask: bool,
    #[serde(default = "word_perch")]
    pub folder: String,
    #[serde(default)]
    pub book: Option<String>,
    #[serde(skip)]
    pub language: Language,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            format: zip_format(),
            notes: true,
            reading: true,
            ask: true,
            folder: word_perch(),
            book: None,
            language: Language::English,
        }
    }
}

#[derive(Debug, Clone)]
pub struct File {
    pub bytes: Vec<u8>,
    pub name: String,
    pub zip: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Notebook {
    pub archived: Option<serde_json::Value>,
    pub pages: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Others {
    pub notebook: Notebook,
    pub recordings: Vec<Recording>,
    pub helpers: Option<serde_json::Value>,
}

pub trait Export<D: Db> {
    fn options_checked(this: &Options) -> Result<Options, D::Failure>;
    fn export(
        db: &D::Conn,
        principal: &str,
        name: &str,
        now: i64,
        options: &Options,
        others: Others,
    ) -> Result<File, D::Failure>;
}

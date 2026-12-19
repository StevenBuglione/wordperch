use serde::Deserialize;
use serde::Serialize;
use wordperch_content::fonts::Checked;
use wordperch_core::db::Db;
use wordperch_core::utf16;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Font {
    pub id: String,
    pub family: String,
    pub style: String,
    pub weight: i32,
    pub italic: bool,
    pub variable: bool,
    pub format: String,
    pub file_name: String,
    pub scripts: Vec<String>,
    pub size: i64,
    pub sha256: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fonts {
    pub fonts: Vec<Font>,
    pub max_file_bytes: i64,
    pub max_fonts: i32,
    pub max_total_bytes: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub family: String,
}

impl Rename {
    pub fn valid(&self) -> bool {
        (1..=80).contains(&utf16::utf16_len(utf16::trim(&self.family)))
            && !self.family.chars().any(utf16::is_iso_control)
    }
}

pub trait FontsCalls<D: Db> {
    fn list(db: &D::Conn, principal: &str) -> Result<Fonts, D::Error>;
    fn data(db: &D::Conn, principal: &str, id: &str) -> Result<(Vec<u8>, String), D::Failure>;
    fn rename(db: &D::Conn, principal: &str, id: &str, family: &str) -> Result<Fonts, D::Failure>;
    fn add(db: &D::Conn, principal: &str, file_name: &str, font: &Checked, now: i64) -> Result<Font, D::Failure>;
    fn remove(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Failure>;
}

use serde::Serialize;
use serde_json::Value;
use wordperch_core::db::Db;

#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPermissions {
    pub libraries: Option<Vec<Value>>,
    pub download: bool,
    pub upload: bool,
    pub metadata: bool,
    pub intelligence: bool,
    pub daily_requests: Option<i64>,
    pub monthly_requests: Option<i64>,
}

impl Default for ReaderPermissions {
    fn default() -> Self {
        Self {
            libraries: None,
            download: true,
            upload: true,
            metadata: true,
            intelligence: true,
            daily_requests: None,
            monthly_requests: None,
        }
    }
}

pub fn provider_id(id: &str) -> Value {
    let number = id == "0"
        || (id.len() <= 9
            && id.starts_with(|c: char| ('1'..='9').contains(&c))
            && id.bytes().all(|b| b.is_ascii_digit()));
    match id.parse::<i64>() {
        Ok(value) if number => Value::from(value),
        _ => Value::from(id),
    }
}

#[expect(clippy::struct_excessive_bools, reason = "the table's own columns")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub libraries: Option<Vec<String>>,
    pub download: bool,
    pub upload: bool,
    pub metadata: bool,
    pub intelligence: bool,
    pub daily_requests: Option<i64>,
    pub monthly_requests: Option<i64>,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            libraries: None,
            download: true,
            upload: true,
            metadata: true,
            intelligence: true,
            daily_requests: None,
            monthly_requests: None,
        }
    }
}

pub trait Permissions<D: Db> {
    fn read(db: &D::Conn, principal: &str) -> Result<ReaderPermissions, D::Failure>;
    fn read_stored(db: &D::Conn, principal: &str) -> Result<Stored, D::Failure>;
    fn set_by(db: &D::Conn, principal: &str) -> Result<Option<String>, D::Failure>;
    fn write(db: &D::Conn, principal: &str, permissions: &Stored, now: i64, set_by: &str) -> Result<(), D::Failure>;
}

use serde::Deserialize;
use serde::Serialize;
use serde::Serializer;
use std::collections::HashSet;
use wordperch_core::db::Db;
use wordperch_core::utf16;

pub const MAX_SHELVES: i64 = 200;

pub const MAX_BOOKS: usize = 5000;

pub const COLLECTION: &str = "collection";

pub const SMART: &str = "smart";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct JavaDouble(pub f64);

impl Serialize for JavaDouble {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let raw = serde_json::value::RawValue::from_string(wordperch_core::java::double_to_string(self.0))
            .map_err(serde::ser::Error::custom)?;
        raw.serialize(serializer)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Rules {
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub series: Vec<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub states: Vec<String>,
    #[serde(default)]
    pub ratings: Vec<String>,
    #[serde(default)]
    pub added_within_days: Option<i32>,
    #[serde(default)]
    pub min_hours: Option<JavaDouble>,
    #[serde(default)]
    pub max_hours: Option<JavaDouble>,
    #[serde(default)]
    pub libraries: Vec<String>,
}

pub fn collection() -> String {
    COLLECTION.to_owned()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    #[serde(default = "collection")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub rules: Option<Rules>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub home: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BooksChange {
    #[serde(default)]
    pub add: Vec<String>,
    #[serde(default)]
    pub remove: Vec<String>,
}

impl BooksChange {
    pub fn valid(&self) -> bool {
        (1..=500).contains(&(self.add.len() + self.remove.len()))
            && self
                .add
                .iter()
                .chain(&self.remove)
                .all(|b| !utf16::is_blank(b) && utf16::utf16_len(b) <= 200)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub ids: Vec<String>,
}

impl Order {
    pub fn valid(&self) -> bool {
        (1..=MAX_BOOKS).contains(&self.ids.len())
            && self.set().len() == self.ids.len()
            && self
                .ids
                .iter()
                .all(|id| !utf16::is_blank(id) && utf16::utf16_len(id) <= 200)
    }

    pub fn set(&self) -> HashSet<&str> {
        self.ids.iter().map(String::as_str).collect()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub description: Option<String>,
    pub rules: Option<Rules>,
    pub sort: String,
    pub shared: bool,
    pub home: bool,
    pub books: Option<i64>,
    pub mine: bool,
    pub owner: Option<String>,
    pub holds: Option<bool>,
    pub updated_at: i64,
}

impl Shelf {
    pub fn smart(&self) -> bool {
        self.kind == SMART
    }
}

#[derive(Debug, Clone)]
pub struct Listed {
    pub mine: Vec<Shelf>,
    pub shared: Vec<Shelf>,
}

pub trait Shelves<D: Db> {
    fn rules_valid(this: &Rules) -> bool;
    fn input_valid(this: &Input) -> bool;
    fn list(db: &D::Conn, principal: &str, connection: &str, book: Option<&str>) -> Result<Listed, D::Error>;
    fn get(db: &D::Conn, principal: &str, connection: &str, id: &str) -> Result<Shelf, D::Failure>;
    fn create(db: &D::Conn, principal: &str, input: &Input, now: i64) -> Result<Shelf, D::Failure>;
    fn update(db: &D::Conn, principal: &str, id: &str, input: &Input, now: i64) -> Result<Shelf, D::Failure>;
    fn remove(db: &D::Conn, principal: &str, id: &str) -> Result<(), D::Failure>;
    fn order(db: &D::Conn, principal: &str, order: &Order) -> Result<(), D::Failure>;
    fn change_books(
        db: &D::Conn,
        principal: &str,
        id: &str,
        change: &BooksChange,
        now: i64,
    ) -> Result<Shelf, D::Failure>;
    fn order_books(db: &D::Conn, principal: &str, id: &str, order: &Order, now: i64) -> Result<(), D::Failure>;
    fn books(db: &D::Conn, id: &str) -> Result<Vec<String>, D::Error>;
}

use serde_json::Value;
use wordperch_core::db::Db;

use crate::own_covers::Seen;

pub const EDITABLE: [&str; 7] = [
    "title",
    "authors",
    "description",
    "date",
    "language",
    "series",
    "number",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub copy: String,
    pub entry: Option<String>,
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Connection,
    Person(Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub field: String,
    pub value: Value,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub library: String,
    pub isbn: Option<String>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy)]
pub struct Edit<'a> {
    pub copy: &'a str,
    pub field: &'a str,
    pub value: &'a Value,
    pub by: &'a str,
    pub now: i64,
}

pub trait OwnDetails<D: Db> {
    fn copies(db: &D::Conn, seen: Seen<'_>) -> Result<Vec<Place>, D::Error>;
    fn details(db: &D::Conn, copy: &str) -> Result<Details, D::Failure>;
    fn edit(db: &D::Conn, edit: Edit<'_>) -> Result<(), D::Failure>;
    fn take_back(db: &D::Conn, copy: &str, field: &str) -> Result<(), D::Failure>;
    fn forget(db: &D::Conn, principal: &str) -> Result<(), D::Error>;
}

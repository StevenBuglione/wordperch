use std::collections::HashMap;

use serde::Serialize;
use wordperch_core::db::Db;

use crate::catalog::query::View;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub id: String,
    pub alone: bool,
    pub playable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub narrator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<i32>,
    pub latest: bool,
    #[serde(skip)]
    pub saved_at: Option<i64>,
}

pub trait Recordings<D: Db> {
    fn recordings(
        db: &D::Conn,
        view: &View,
        principal: &str,
        books: &[&str],
    ) -> Result<HashMap<String, Recording>, D::Error>;
    fn audiobooks_of(db: &D::Conn, book: &str) -> Result<Vec<String>, D::Error>;
    fn book_of(db: &D::Conn, audiobook: &str) -> Result<Option<String>, D::Error>;
    fn recorded(db: &D::Conn, view: &View) -> Result<Vec<String>, D::Error>;
    fn listening(db: &D::Conn, view: &View, principal: &str) -> Result<Vec<(String, i64)>, D::Error>;
}

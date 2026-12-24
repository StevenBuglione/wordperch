use std::collections::HashMap;

use wordperch_core::db::Db;

use crate::catalog::query::View;

pub const ADMIN: &str = "admin";
pub const LIBRARY: &str = "library";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Learned<'a> {
    pub book: &'a str,
    pub origin: &'a str,
    pub year: Option<i32>,
}

pub trait FirstPublished<D: Db> {
    fn keep_first_published(db: &D::Conn, learned: Learned<'_>, now: i64) -> Result<(), D::Error>;
    fn first_published(db: &D::Conn, books: &[&str]) -> Result<HashMap<String, i32>, D::Error>;
    fn series_published(view: &View, db: &D::Conn) -> Result<HashMap<String, (i32, i32)>, D::Error>;
}

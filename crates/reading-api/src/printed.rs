use std::collections::{HashMap, HashSet};

use wordperch_core::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begins {
    pub href: String,
    pub offset: i32,
    pub number: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stretch {
    pub href: String,
    pub offset: i32,
    pub ends: i32,
    pub number: Option<i32>,
    pub title: Option<String>,
    pub starts: bool,
    pub listed: bool,
    pub words: i64,
}

#[must_use]
pub fn files_hold_several(chapters: &[Stretch]) -> bool {
    let mut holding = HashSet::new();
    let listed = chapters.iter().filter(|one| one.starts && one.listed);
    listed.map(|one| &one.href).any(|href| !holding.insert(href))
}

pub trait Printed<D: Db> {
    fn looked(db: &D::Conn, edition: &str, rule: i64) -> Result<Option<bool>, D::Failure>;
    fn keep(db: &D::Conn, edition: &str, rule: i64, chapters: Option<&[Stretch]>) -> Result<(), D::Failure>;
    fn wanted_without(db: &D::Conn, rule: i64) -> Result<Option<String>, D::Failure>;
    fn chapters(db: &D::Conn, edition: &str) -> Result<Vec<Begins>, D::Failure>;
    fn stretches(db: &D::Conn, editions: &[String]) -> Result<HashMap<String, Vec<Stretch>>, D::Failure>;
    fn chapter_at(db: &D::Conn, edition: &str, href: &str, offset: i32) -> Result<Option<i32>, D::Failure>;
}

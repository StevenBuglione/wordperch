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

const fn begins(one: &Stretch) -> bool {
    one.starts && one.listed
}

fn files_hold_several(chapters: &[Stretch]) -> bool {
    let mut holding = HashSet::new();
    let listed = chapters.iter().filter(|one| begins(one));
    listed.map(|one| &one.href).any(|href| !holding.insert(href))
}

fn a_number_is_missing(chapters: &[Stretch]) -> bool {
    chapters.iter().enumerate().any(|(at, first)| {
        let after = chapters.get(at + 1..).unwrap_or_default();
        let mut own = after.iter().take_while(|one| !one.starts);
        let next = after.iter().find(|one| begins(one)).and_then(|next| next.number);
        let known = first.number.filter(|_| begins(first)).zip(next);
        known.is_some_and(|(number, next)| next != number + 1) && own.any(|one| one.ends > one.offset)
    })
}

#[must_use]
pub fn chapters_are_printed(chapters: &[Stretch]) -> bool {
    let numbered = chapters.iter().filter(|one| begins(one) && one.number.is_some());
    files_hold_several(chapters) || numbered.count() > 1 && !a_number_is_missing(chapters)
}

pub trait Printed<D: Db> {
    fn looked(db: &D::Conn, edition: &str, rule: i64) -> Result<Option<bool>, D::Failure>;
    fn keep(db: &D::Conn, edition: &str, rule: i64, chapters: Option<&[Stretch]>) -> Result<(), D::Failure>;
    fn wanted_without(db: &D::Conn, rule: i64) -> Result<Option<String>, D::Failure>;
    fn chapters(db: &D::Conn, edition: &str) -> Result<Vec<Begins>, D::Failure>;
    fn stretches(db: &D::Conn, editions: &[String]) -> Result<HashMap<String, Vec<Stretch>>, D::Failure>;
    fn chapter_at(db: &D::Conn, edition: &str, href: &str, offset: i32) -> Result<Option<i32>, D::Failure>;
    fn chapter_name(db: &D::Conn, edition: &str, href: &str, offset: i32) -> Result<Option<String>, D::Failure>;
    fn chapter_names(db: &D::Conn, edition: &str, href: &str) -> Result<Vec<String>, D::Failure>;
}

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

#[must_use]
pub fn whole_chapters(stretches: &[Stretch]) -> Vec<Stretch> {
    let whole = stretches.chunk_by(|_, next| !next.starts).filter_map(|own| {
        let (first, last) = own.first().zip(own.last())?;
        Some(Stretch {
            number: last.number,
            title: last.title.clone(),
            ..first.clone()
        })
    });
    whole.collect()
}

fn files_hold_several(chapters: &[Stretch]) -> bool {
    let mut holding = HashSet::new();
    let listed = chapters.iter().filter(|one| begins(one));
    listed.map(|one| &one.href).any(|href| !holding.insert(href))
}

fn a_number_is_missing(chapters: &[Stretch], stretches: &[Stretch]) -> bool {
    let own = stretches.chunk_by(|_, next| !next.starts);
    chapters.iter().zip(own).enumerate().any(|(at, (first, own))| {
        let after = chapters.get(at + 1..).unwrap_or_default();
        let next = after.iter().find(|one| begins(one)).and_then(|next| next.number);
        let known = first.number.filter(|_| begins(first)).zip(next);
        let goes_on = own.iter().skip(1).any(|one| one.ends > one.offset);
        known.is_some_and(|(number, next)| next != number + 1) && goes_on
    })
}

#[must_use]
pub fn chapters_are_printed(stretches: &[Stretch]) -> bool {
    let chapters = whole_chapters(stretches);
    let numbered = chapters.iter().filter(|one| begins(one) && one.number.is_some());
    files_hold_several(&chapters) || numbered.count() > 1 && !a_number_is_missing(&chapters, stretches)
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

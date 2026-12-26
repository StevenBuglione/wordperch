use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_library_api::catalog::states::CHAPTER_MIN_CHARS;
use wordperch_store::CachedReads as _;

type Counted = HashMap<String, i32>;

pub(crate) struct Called<'a> {
    db: &'a Connection,
    counted: HashMap<String, Counted>,
}

fn only_a_number(title: &str) -> bool {
    let numeral = |c: char| c.is_numeric() || "ivxlcdmIVXLCDM".contains(c);
    let mark = |c: char| c.is_whitespace() || ".:)\u{2013}\u{2014}-".contains(c);
    title.chars().all(|c| numeral(c) || mark(c))
}

fn called(number: Option<i32>, title: Option<&str>) -> Option<String> {
    let title = title.map(str::trim).filter(|title| !title.is_empty());
    match (number, title) {
        (Some(number), Some(title)) if only_a_number(title) => Some(format!("Chapter {number}")),
        (_, Some(title)) => Some(title.to_owned()),
        (Some(number), None) => Some(format!("Chapter {number}")),
        (None, None) => None,
    }
}

impl<'a> Called<'a> {
    pub(crate) fn new(db: &'a Connection) -> Self {
        Self {
            db,
            counted: HashMap::new(),
        }
    }

    pub(crate) fn at(&mut self, edition: &str, href: &str, offset: i32) -> rusqlite::Result<Option<String>> {
        let listed: Option<(Option<i32>, Option<String>)> = self
            .db
            .query_row_cached(
                "SELECT number, title FROM reading_chapter WHERE edition_id=? AND href=? AND utf16_offset<=?
                 ORDER BY utf16_offset DESC LIMIT 1",
                params![edition, href, offset],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match listed {
            Some((number, title)) => Ok(called(number, title.as_deref())),
            None => Ok(called(self.count(edition)?.get(href).copied(), None)),
        }
    }

    pub(crate) fn within(&mut self, edition: &str, href: &str) -> rusqlite::Result<Vec<String>> {
        let mut select = self.db.prepare_cached(
            "SELECT number, title FROM reading_chapter WHERE edition_id=? AND href=? ORDER BY utf16_offset",
        )?;
        let listed = select.query_map([edition, href], |r| {
            Ok(called(r.get(0)?, r.get::<_, Option<String>>(1)?.as_deref()))
        })?;
        let listed: Vec<Option<String>> = listed.collect::<rusqlite::Result<_>>()?;
        if listed.is_empty() {
            return Ok(called(self.count(edition)?.get(href).copied(), None)
                .into_iter()
                .collect());
        }
        Ok(listed.into_iter().flatten().collect())
    }

    fn count(&mut self, edition: &str) -> rusqlite::Result<&Counted> {
        if !self.counted.contains_key(edition) {
            let found = count(self.db, edition)?;
            self.counted.insert(edition.to_owned(), found);
        }
        Ok(self.counted.entry(edition.to_owned()).or_default())
    }
}

fn count(db: &Connection, edition: &str) -> rusqlite::Result<Counted> {
    let has_contents: bool = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reading_chapter WHERE edition_id=?)",
        [edition],
        |r| r.get(0),
    )?;
    if has_contents {
        return Ok(Counted::new());
    }
    let mut select =
        db.prepare_cached("SELECT href FROM reading_resource WHERE edition_id=? AND length(text)>=? ORDER BY rowid")?;
    let long = select.query_map(params![edition, CHAPTER_MIN_CHARS], |r| r.get(0))?;
    let long: Vec<String> = long.collect::<rusqlite::Result<_>>()?;
    if long.len() < 2 {
        return Ok(Counted::new());
    }
    Ok(long.into_iter().zip(1..).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_said_once_and_a_bare_number_is_a_chapter() {
        for (number, title, said) in [
            (
                Some(7),
                Some("Chapter 7: The Oiled Gate"),
                Some("Chapter 7: The Oiled Gate"),
            ),
            (Some(7), Some("7. The Oiled Gate"), Some("7. The Oiled Gate")),
            (Some(7), Some(" VII. "), Some("Chapter 7")),
            (Some(7), Some("7"), Some("Chapter 7")),
            (Some(7), None, Some("Chapter 7")),
            (None, Some("Prologue"), Some("Prologue")),
            (None, Some("  "), None),
            (None, None, None),
        ] {
            assert_eq!(called(number, title).as_deref(), said, "{number:?} {title:?}");
        }
    }
}

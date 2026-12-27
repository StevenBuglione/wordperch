use rusqlite::{Connection, OptionalExtension as _};
use serde_json::Value as Json;

use super::query::columns_of;
use super::{Row, WritesError};

mod chats;
mod choices;
#[cfg(test)]
mod decisions;
mod helpers;
mod library;
mod notebook;
mod reading;

pub(super) const FULL: &str = "1";
pub(super) const PART: char = '@';
pub(super) const OF_A_SOURCE: (&str, &str) = ("source", "source_state");
pub(super) const BEFORE: &str = "@before";

pub(super) struct Kind {
    pub(super) name: &'static str,
    pub(super) table: &'static str,
    pub(super) key: &'static [&'static str],
    pub(super) columns: Columns,
    pub(super) newer: &'static [&'static str],
    pub(super) removable: bool,
    pub(super) requires: &'static [(&'static str, &'static str)],
    pub(super) needs_its_book: bool,
    pub(super) only_withdrawn: bool,
    pub(super) only_changes: Option<&'static [&'static str]>,
    pub(super) uncompared: &'static [&'static str],
    pub(super) follows: &'static [&'static str],
    pub(super) closes: Option<&'static str>,
    pub(super) out_of_sight: Option<OutOfSight>,
    pub(super) only: &'static str,
    pub(super) parts: &'static [Part],
}

#[derive(Clone, Copy)]
pub(super) enum OutOfSight {
    OnceSet(&'static str),
    Unless(&'static str, &'static str),
}

#[derive(Clone, Copy)]
pub(super) enum Columns {
    Except(&'static [&'static str]),
    Only(&'static [&'static str]),
}

pub(super) struct Part {
    pub(super) table: &'static str,
    pub(super) of: &'static str,
    pub(super) key: &'static [&'static str],
    pub(super) except: &'static [&'static str],
}

impl Part {
    pub(super) fn label(&self) -> String {
        format!("{PART}{}", self.table)
    }

    pub(super) fn carried(&self, held: &[String]) -> Vec<String> {
        without(held, self.except)
    }
}

impl Kind {
    pub(super) fn requires(&self) -> impl Iterator<Item = &(&'static str, &'static str)> {
        const READER: [(&str, &str); 1] = [("principal_id", "library_reader")];
        const BOOK: [(&str, &str); 2] = [("book_id", "library_series"), ("edition_id", "reading_edition")];
        let book: &[_] = if self.needs_its_book { &BOOK } else { &[] };
        READER.iter().chain(book).chain(self.requires)
    }

    pub(super) fn source_missing_in(&self, db: &Connection, row: &Row) -> Result<Option<String>, WritesError> {
        let source = row.get("source").and_then(Json::as_str);
        let Some(source) = source.filter(|_| self.requires.contains(&OF_A_SOURCE)) else {
            return Ok(None);
        };
        let there = !columns_of(db, "main", "source_state")?.is_empty()
            && db
                .query_row("SELECT 1 FROM source_state WHERE source=?", [source], |_| Ok(()))
                .optional()?
                .is_some();
        Ok((!there).then(|| source.to_owned()))
    }

    pub(super) fn order(&self) -> String {
        if self.newer.is_empty() {
            return "1".to_owned();
        }
        self.newer
            .iter()
            .map(|c| format!("CAST(coalesce({c}, 0) AS INTEGER)"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(super) fn is_seen(&self, row: &Row) -> bool {
        let held = |column: &str| row.get(column).filter(|value| !value.is_null());
        match self.out_of_sight {
            None => true,
            Some(OutOfSight::OnceSet(column)) => held(column).is_none(),
            Some(OutOfSight::Unless(column, shown)) => held(column).and_then(Json::as_str) == Some(shown),
        }
    }

    pub(super) fn is_whole(&self) -> bool {
        self.only == FULL && matches!(self.columns, Columns::Except(_))
    }

    pub(super) fn carried(&self, held: &[String]) -> Vec<String> {
        match self.columns {
            Columns::Except(names) => without(held, names),
            Columns::Only(names) => held
                .iter()
                .filter(|name| self.key.contains(&name.as_str()) || names.contains(&name.as_str()))
                .cloned()
                .collect(),
        }
    }
}

fn without(held: &[String], names: &[&str]) -> Vec<String> {
    held.iter()
        .filter(|name| !names.contains(&name.as_str()))
        .cloned()
        .collect()
}

const fn kind(name: &'static str, table: &'static str, key: &'static [&'static str]) -> Kind {
    Kind {
        name,
        table,
        key,
        columns: Columns::Except(&[]),
        newer: &[],
        removable: false,
        requires: &[],
        needs_its_book: true,
        only_withdrawn: false,
        only_changes: None,
        uncompared: &[],
        follows: &[],
        closes: None,
        out_of_sight: None,
        only: FULL,
        parts: &[],
    }
}

const fn part(table: &'static str, of: &'static str, key: &'static [&'static str]) -> Part {
    Part {
        table,
        of,
        key,
        except: &[],
    }
}

pub(super) fn compared() -> std::slice::Iter<'static, Kind> {
    reading::COMPARED.iter()
}

pub(super) fn all() -> impl DoubleEndedIterator<Item = &'static Kind> {
    compared()
        .chain(reading::KINDS)
        .chain(notebook::KINDS)
        .chain(chats::KINDS)
        .chain(choices::KINDS)
        .chain(library::KINDS)
        .chain(helpers::KINDS)
}

pub(super) fn thing(table: &str) -> &'static str {
    match table {
        "library_reader" => "reader",
        "library_series" | "library_copy" | "folder_entry" => "book",
        "reading_edition" => "edition",
        "reader_note" => "note",
        "audiobook_recording" => "audiobook",
        "notebook_page" => "page",
        "notebook_rule" => "rule",
        "ai_thread" => "chat",
        "ai_project" => "project",
        "reader_shelf" => "shelf",
        "screen_works" => "film",
        "helper" => "helper",
        "source_state" => "source",
        _ => "study note",
    }
}

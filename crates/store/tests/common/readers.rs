#[path = "readers/aloud.rs"]
mod aloud;
#[path = "readers/editions.rs"]
mod editions;
#[path = "readers/facts.rs"]
mod facts;
#[path = "readers/films.rs"]
mod films;
#[path = "readers/helped.rs"]
mod helped;
#[path = "readers/history.rs"]
mod history;
#[path = "readers/plugin_facts.rs"]
mod plugin_facts;
#[path = "readers/spaces.rs"]
mod spaces;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rusqlite::Connection;
use rusqlite::types::Value;

pub(crate) const ADDED_BOOKS: u64 = 128;
pub(crate) const FITTED_BOOKS: u64 = 132;
const CAUGHT_UP: u64 = 133;
const TIDIED_UP: u64 = 138;
const CHAPTER_QUESTION: u64 = 140;
const FILMS: u64 = 141;
const AUDIOBOOKS: u64 = 142;
const CORRECTED_CHAPTERS: u64 = 145;
pub(crate) const WATCHING: u64 = 149;
pub(crate) const HELPERS: u64 = 150;
const FILM_SUBTITLES: u64 = 151;
const AI_ACCESS_LEFT_OPEN: u64 = 152;
const HELPER_EVENTS: u64 = 153;
pub(crate) const NOTE_PAIRS: u64 = 154;
const PROJECTS: u64 = 157;
const READING_STARTS: u64 = 158;
const VAULT_KEYS_BEFORE: u64 = 159;
const NEWS_IN_EVERY_LANGUAGE: u64 = 160;
const READING_ALOUD_RECEIPTS: u64 = 161;

pub(crate) fn history() -> impl Iterator<Item = &'static (u64, &'static [&'static str])> {
    history::HISTORY
        .iter()
        .chain(films::FILM_HISTORY)
        .chain(helped::HELPED)
        .chain(aloud::ALOUD_HISTORY)
}

pub(crate) fn facts() -> impl Iterator<Item = &'static Fact> {
    facts::FACTS
        .iter()
        .chain(plugin_facts::PLUGIN_FACTS)
        .chain(editions::EDITION_FACTS)
        .chain(spaces::FACTS)
        .chain(aloud::ALOUD_FACTS)
}

pub(crate) struct Fact {
    pub(crate) name: &'static str,
    pub(crate) since: u64,
    sql: Sql,
}

enum Sql {
    Same(&'static str),
    Changed {
        at: u64,
        before: &'static str,
        after: &'static str,
    },
}

impl Fact {
    pub(crate) fn sql(&self, version: u64) -> &'static str {
        match self.sql {
            Sql::Same(sql) => sql,
            Sql::Changed { at, before, after } => {
                if version < at {
                    before
                } else {
                    after
                }
            }
        }
    }
}

pub(crate) type Rows = Vec<Vec<Option<String>>>;

pub(crate) fn rows(db: &Connection, sql: &str) -> Rows {
    let mut statement = db.prepare(sql).unwrap_or_else(|e| panic!("{sql}: {e}"));
    let columns = statement.column_count();
    let rows = statement
        .query_map([], |row| {
            (0..columns)
                .map(|i| {
                    Ok(match row.get::<_, Value>(i)? {
                        Value::Null => None,
                        Value::Integer(n) => Some(n.to_string()),
                        Value::Real(x) => Some(x.to_string()),
                        Value::Text(t) => Some(t),
                        Value::Blob(b) => Some(b.iter().fold(String::new(), |mut hex, byte| {
                            let _ = write!(hex, "{byte:02x}");
                            hex
                        })),
                    })
                })
                .collect()
        })
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
    rows.collect::<Result<_, _>>().unwrap_or_else(|e| panic!("{sql}: {e}"))
}

pub(crate) fn read(db: &Connection, version: u64) -> BTreeMap<&'static str, Rows> {
    facts()
        .filter(|fact| fact.since <= version)
        .map(|fact| (fact.name, rows(db, fact.sql(version))))
        .collect()
}

pub(crate) fn write(db: &Connection, version: u64) {
    for (_, statements) in history().filter(|(at, _)| *at == version) {
        for sql in *statements {
            db.execute_batch(sql)
                .unwrap_or_else(|e| panic!("V{version}: {sql}: {e}"));
        }
    }
}

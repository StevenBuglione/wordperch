mod service;

use std::collections::{HashMap, HashSet};
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;
use wordperch_core::gone;
use wordperch_core::language::Language;
pub use wordperch_reading_api::account::{AiLog, AiRead, Change, Data, Preferences, Values};
use wordperch_store::{Error, Result};

const ROUTES: &[&str] = &["every", "phone", "inbox", "off"];
const QUIET: &[&str] = &["off", "21-7", "22-7", "23-8"];
const REMINDER: &[&str] = &["off", "19:00", "20:00", "21:00", "22:00"];
const LANGUAGES: &[&str] = &["device", "en", "es", "en-XA"];

pub const DEFAULTS: &[(&str, &str, &[&str])] = &[
    ("notify.newBooks", "inbox", ROUTES),
    ("notify.xray", "inbox", ROUTES),
    ("notify.admin", "inbox", ROUTES),
    ("notify.helpers", "phone", ROUTES),
    ("notify.quiet", "22-7", QUIET),
    ("notify.whileReading", "hold", &["hold", "alert"]),
    ("notify.reminder", "off", REMINDER),
    ("ask.keepDays", "90", &["7", "30", "90", "365", "0"]),
    ("ui.language", "device", LANGUAGES),
    ("library.missingVolumes", "show", &["show", "hide"]),
    ("voice.talk", "on", &["on", "off"]),
];

pub fn preferences(db: &Connection, principal: &str) -> rusqlite::Result<Preferences> {
    let stored: HashMap<String, String> = db
        .prepare_cached("SELECT name, value FROM reader_preference WHERE principal_id=?")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let values = DEFAULTS
        .iter()
        .map(|(name, default, allowed)| {
            let value = stored
                .get(*name)
                .filter(|v| allowed.contains(&v.as_str()))
                .map_or(*default, String::as_str);
            ((*name).to_owned(), Value::String(value.to_owned()))
        })
        .collect();
    Ok(Preferences { values })
}

pub fn change(db: &Connection, principal: &str, values: &[(String, String)], now: i64) -> Result<Preferences> {
    if values.is_empty() || values.len() > DEFAULTS.len() {
        return Err(Error::Failure("invalid_preferences"));
    }
    for (name, value) in values {
        let rule = DEFAULTS
            .iter()
            .find(|(n, _, _)| n == name)
            .ok_or(Error::Failure("invalid_preferences"))?;
        if !rule.2.contains(&value.as_str()) {
            return Err(Error::Failure("invalid_preferences"));
        }
    }
    let mut upsert = db.prepare_cached(
        "INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES(?,?,?,?)
         ON CONFLICT(principal_id, name) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
    )?;
    for (name, value) in values {
        upsert.execute(params![principal, name, value, now])?;
    }
    if values.iter().any(|(name, _)| name == "ask.keepDays") {
        prune(db, principal, now)?;
    }
    Ok(preferences(db, principal)?)
}

fn keep_days(db: &Connection, principal: &str) -> rusqlite::Result<i64> {
    Ok(preferences(db, principal)?.value("ask.keepDays").parse().unwrap_or(90))
}

pub fn prune(db: &Connection, principal: &str, now: i64) -> rusqlite::Result<()> {
    let days = keep_days(db, principal)?;
    if days == 0 {
        return Ok(());
    }
    db.execute(
        "DELETE FROM ask_history WHERE principal_id=? AND created_at < ?",
        params![principal, now - days * 86_400],
    )?;
    Ok(())
}

fn count(db: &Connection, sql: &str, principal: &str) -> rusqlite::Result<i64> {
    Ok(db
        .query_row_cached(sql, [principal], |r| r.get(0))
        .optional()?
        .unwrap_or(0))
}

fn started_books(db: &Connection, principal: &str) -> rusqlite::Result<usize> {
    let mut books: HashSet<String> = db
        .prepare_cached(
            "SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?",
        )?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let kavita = db
        .prepare_cached(
            "SELECT b.book_id FROM catalog_progress p JOIN catalog_book b ON b.connection_id=p.connection_id
               AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
             WHERE p.principal_id=? AND p.pages_read > 0",
        )?
        .query_map([principal], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    books.extend(kavita);
    Ok(books.len())
}

pub fn data(db: &Connection, principal: &str) -> rusqlite::Result<Data> {
    let first_saved: Option<i64> = db.query_row_cached(
        "SELECT MIN(saved_at) FROM reading_checkpoint WHERE principal_id=? AND saved_at > 0",
        [principal],
        |r| r.get(0),
    )?;
    let first_kavita: Option<String> = db.query_row_cached(
        "SELECT MIN(last_read_at) FROM catalog_progress WHERE principal_id=? AND pages_read > 0",
        [principal],
        |r| r.get(0),
    )?;
    let first_kavita = first_kavita.map(|t| kavita_time(&t)).filter(|t| *t > 0);
    let since = [first_saved, first_kavita]
        .into_iter()
        .flatten()
        .min()
        .map(|at| wordperch_core::java::civil(at.div_euclid(86_400)).0);
    Ok(Data {
        books: i64::try_from(started_books(db, principal)?).unwrap_or(i64::MAX),
        since,
        notes: count(
            db,
            "SELECT COUNT(*) FROM reader_note WHERE principal_id=? AND body <> ''",
            principal,
        )?,
        highlights: count(
            db,
            "SELECT COUNT(*) FROM reader_note WHERE principal_id=? AND body = ''",
            principal,
        )?,
        asks: count(db, "SELECT COUNT(*) FROM ask_history WHERE principal_id=?", principal)?,
        ask_keep_days: keep_days(db, principal)?,
    })
}

pub fn kavita_time(value: &str) -> i64 {
    wordperch_core::reading::kavita::kavita_time(Some(value))
}

fn title_of<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    book: Option<&str>,
    language: Language,
) -> rusqlite::Result<String> {
    let title = book.map(|book| L::book_title(db, book)).transpose()?;
    Ok(title.map_or_else(|| gone::book(language).to_owned(), |title| gone::said(title, language)))
}

pub fn ai_log<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    language: Language,
) -> rusqlite::Result<AiLog> {
    let asks: Vec<(Option<String>, String, Option<i64>, i64)> = db
        .prepare_cached("SELECT book_id, question, up_to, created_at FROM ask_history WHERE principal_id=? ORDER BY created_at DESC LIMIT 200")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut entries = Vec::new();
    for (book, question, up_to, at) in asks {
        entries.push(AiRead {
            at,
            feature: "Ask",
            title: title_of::<L>(db, book.as_deref(), language)?,
            book_id: book,
            read: up_to.map_or_else(
                || {
                    language
                        .pick("The pages you had read", "Las páginas que habías leído")
                        .to_owned()
                },
                |n| match language {
                    Language::English => format!("Chapters 1 to {n}"),
                    Language::Spanish => format!("Capítulos 1 a {n}"),
                },
            ),
            why: match language {
                Language::English => format!("You asked: \u{201C}{question}\u{201D}"),
                Language::Spanish => format!("Preguntaste: \u{ab}{question}\u{bb}"),
            },
        });
    }
    let jobs: Vec<(Option<String>, String, i64)> = db
        .prepare_cached(
            "SELECT series_id, recipe, state, updated_at FROM metadata_job
             WHERE principal_id=? AND state IN ('running', 'succeeded', 'partial') ORDER BY updated_at DESC LIMIT 200",
        )?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (book, recipe, at) in jobs {
        entries.push(AiRead {
            at,
            feature: "X-Ray",
            title: title_of::<L>(db, book.as_deref(), language)?,
            book_id: book,
            read: language.pick("The whole book", "Todo el libro").to_owned(),
            why: match language {
                Language::English => {
                    format!("To build its X-Ray guide ({recipe}). Each fact stays hidden until you reach its chapter.")
                }
                Language::Spanish => format!(
                    "Para preparar su guía de X-Ray ({recipe}). Cada dato sigue oculto hasta que llegas a su capítulo."
                ),
            },
        });
    }
    entries.sort_by_key(|e| std::cmp::Reverse(e.at));
    entries.truncate(200);
    Ok(AiLog { entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kavita_times_read_as_instants_or_utc() {
        assert_eq!(kavita_time("1970-01-02T00:00:00Z"), 86_400);
        assert_eq!(kavita_time("1970-01-02T00:00:00.1234567"), 86_400);
        assert_eq!(kavita_time("1970-01-02T01:00:00+01:00"), 86_400);
        assert_eq!(kavita_time("1970-01-02T00:00"), 86_400);
        assert_eq!(kavita_time("1970-01-02T00:00Z"), 86_400);
        assert_eq!(kavita_time(""), 0);
        assert_eq!(kavita_time("yesterday"), 0);
        assert_eq!(kavita_time("2023-02-29T00:00:00"), 0);
    }

    #[test]
    fn changes_keep_their_order() {
        let change: Change = serde_json::from_str(r#"{"values":{"b":"1","a":"2","b":"3"}}"#).unwrap();
        assert_eq!(
            change.values.0,
            vec![("b".to_owned(), "3".to_owned()), ("a".to_owned(), "2".to_owned())]
        );
        assert!(serde_json::from_str::<Change>(r#"{"values":{"a":1}}"#).is_err());
    }
}

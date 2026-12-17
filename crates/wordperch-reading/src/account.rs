//! What the server keeps for a reader on every device (Kotlin `library/ReaderAccount.kt`, `ReaderAccountStore`):
//! their settings, what they have here for Settings, Your data, and what the server's AI read for them.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wordperch_accounts::{Error, Result};
use wordperch_library::catalog::title;

const ROUTES: &[&str] = &["every", "phone", "inbox", "off"];
const QUIET: &[&str] = &["off", "21-7", "22-7", "23-8"];
const REMINDER: &[&str] = &["off", "19:00", "20:00", "21:00", "22:00"];
const LANGUAGES: &[&str] = &["device", "en", "es", "en-XA"];

/// Every setting the server keeps for a reader, its default and the values it accepts, in Kotlin's order (which is
/// the order of the reply's keys).
pub const DEFAULTS: &[(&str, &str, &[&str])] = &[
    ("notify.newBooks", "inbox", ROUTES),
    ("notify.xray", "inbox", ROUTES),
    ("notify.admin", "inbox", ROUTES),
    ("notify.quiet", "22-7", QUIET),
    ("notify.whileReading", "hold", &["hold", "alert"]),
    ("notify.reminder", "off", REMINDER),
    ("ask.keepDays", "90", &["7", "30", "90", "365", "0"]),
    ("ui.language", "device", LANGUAGES),
    ("library.missingVolumes", "show", &["show", "hide"]),
];

/// `ReaderPreferences`: each named setting's value, defaults filled in.
#[derive(Debug, Clone, Serialize)]
pub struct Preferences {
    pub values: Map<String, Value>,
}

impl Preferences {
    fn value(&self, name: &str) -> &str {
        self.values.get(name).and_then(Value::as_str).unwrap_or_default()
    }
}

/// `ReaderPreferencesChange`: settings to change, in the order the request names them.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub values: Values,
}

/// A JSON object of strings, in its order; a key named twice keeps its first place and its last value, as Kotlin's
/// `LinkedHashMap` does.
#[derive(Debug, Clone)]
pub struct Values(pub Vec<(String, String)>);

impl<'de> Deserialize<'de> for Values {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        Map::<String, Value>::deserialize(deserializer)?
            .into_iter()
            .map(|(k, v)| match v {
                Value::String(v) => Ok((k, v)),
                _ => Err(serde::de::Error::custom("a setting's value is text")),
            })
            .collect::<std::result::Result<_, _>>()
            .map(Values)
    }
}

pub fn preferences(db: &Connection, principal: &str) -> rusqlite::Result<Preferences> {
    let stored: HashMap<String, String> = db
        .prepare("SELECT name, value FROM reader_preference WHERE principal_id=?")?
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
    let mut upsert = db.prepare(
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

/// Removes questions older than the reader keeps them; 0 keeps them until the reader clears them.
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

/// `ReaderData`: what the server keeps for a reader, for Settings, Your data.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    pub books: i64,
    pub since: Option<i64>,
    pub notes: i64,
    pub highlights: i64,
    pub asks: i64,
    pub ask_keep_days: i64,
}

fn count(db: &Connection, sql: &str, principal: &str) -> rusqlite::Result<i64> {
    Ok(db.query_row(sql, [principal], |r| r.get(0)).optional()?.unwrap_or(0))
}

/// The books a reader has started here or in Kavita, by WordPerch book ID.
fn started_books(db: &Connection, principal: &str) -> rusqlite::Result<usize> {
    let mut books: HashSet<String> = db
        .prepare(
            "SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?",
        )?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let kavita = db
        .prepare(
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
    let first_saved: Option<i64> = db.query_row(
        "SELECT MIN(saved_at) FROM reading_checkpoint WHERE principal_id=? AND saved_at > 0",
        [principal],
        |r| r.get(0),
    )?;
    let first_kavita: Option<String> = db.query_row(
        "SELECT MIN(last_read_at) FROM catalog_progress WHERE principal_id=? AND pages_read > 0",
        [principal],
        |r| r.get(0),
    )?;
    let first_kavita = first_kavita.map(|t| kavita_time(&t)).filter(|t| *t > 0);
    let since = [first_saved, first_kavita]
        .into_iter()
        .flatten()
        .min()
        .map(|at| wordperch_domain::java::civil(at.div_euclid(86_400)).0);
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

/// Kotlin's `kavitaTime`: an ISO instant, else a local date and time read as UTC, else 0.
pub fn kavita_time(value: &str) -> i64 {
    if wordperch_domain::kotlin::is_blank(value) {
        return 0;
    }
    instant(value)
        .or_else(|| local(value.strip_suffix('Z').unwrap_or(value)).map(|(seconds, _)| seconds))
        .unwrap_or(0)
}

/// `Instant.parse`: a local date and time with seconds, then `Z` or an offset.
fn instant(value: &str) -> Option<i64> {
    let split = value.rfind(['Z', '+', '-']).filter(|at| *at > 10)?;
    let (local_part, zone) = value.split_at(split);
    let (seconds, had_seconds) = local(local_part)?;
    if !had_seconds {
        return None;
    }
    let offset = wordperch_domain::java::offset(zone)?;
    Some(seconds - i64::from(offset))
}

/// `LocalDateTime.parse`: `yyyy-MM-ddTHH:mm[:ss[.fraction]]`, as epoch seconds at UTC, and whether it had seconds.
fn local(value: &str) -> Option<(i64, bool)> {
    let (date, time) = value.split_once('T')?;
    let number = |text: &str, digits: usize| -> Option<i64> {
        (text.len() == digits && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
    };
    let mut parts = date.split('-');
    let (year, month, day) = (
        number(parts.next()?, 4)?,
        number(parts.next()?, 2)?,
        number(parts.next()?, 2)?,
    );
    if parts.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    let month = u32::try_from(month).ok()?;
    let day = u32::try_from(day).ok()?;
    let length = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=length).contains(&day) {
        return None;
    }
    let mut clock = time.splitn(3, ':');
    let hour = number(clock.next()?, 2)?;
    let minute = number(clock.next()?, 2)?;
    let second = match clock.next() {
        None => None,
        Some(rest) => {
            let (whole, fraction) = rest.split_once('.').unwrap_or((rest, ""));
            if rest.contains('.')
                && (fraction.is_empty() || fraction.len() > 9 || !fraction.bytes().all(|b| b.is_ascii_digit()))
            {
                return None;
            }
            Some(number(whole, 2)?)
        }
    };
    if hour > 23 || minute > 59 || second.is_some_and(|s| s > 59) {
        return None;
    }
    let days = wordperch_domain::java::epoch_day(year, month, day);
    Some((
        days * 86_400 + hour * 3600 + minute * 60 + second.unwrap_or(0),
        second.is_some(),
    ))
}

/// One time the server's AI read part of a book for this reader, and why (`AiReadEntry`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRead {
    pub at: i64,
    pub feature: &'static str,
    pub book_id: Option<String>,
    pub title: String,
    pub read: String,
    pub why: String,
}

/// `AiReadLog`.
#[derive(Debug, Clone, Serialize)]
pub struct AiLog {
    pub entries: Vec<AiRead>,
}

fn title_of(db: &Connection, book: Option<&str>) -> rusqlite::Result<String> {
    match book {
        Some(book) => title(db, book),
        None => Ok("A book no longer on the server".to_owned()),
    }
}

/// What X-Ray and Ask read for this reader, newest first.
pub fn ai_log(db: &Connection, principal: &str) -> rusqlite::Result<AiLog> {
    const LIMIT: i64 = 200;
    let asks: Vec<(Option<String>, String, Option<i64>, i64)> = db
        .prepare("SELECT book_id, question, up_to, created_at FROM ask_history WHERE principal_id=? ORDER BY created_at DESC LIMIT ?")?
        .query_map(params![principal, LIMIT], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut entries = Vec::new();
    for (book, question, up_to, at) in asks {
        entries.push(AiRead {
            at,
            feature: "Ask",
            title: title_of(db, book.as_deref())?,
            book_id: book,
            read: up_to.map_or_else(|| "The pages you had read".to_owned(), |n| format!("Chapters 1 to {n}")),
            why: format!("You asked: \u{201C}{question}\u{201D}"),
        });
    }
    let jobs: Vec<(Option<String>, String, i64)> = db
        .prepare(
            "SELECT series_id, recipe, state, updated_at FROM metadata_job
             WHERE principal_id=? AND state IN ('running', 'succeeded', 'partial') ORDER BY updated_at DESC LIMIT ?",
        )?
        .query_map(params![principal, LIMIT], |r| Ok((r.get(0)?, r.get(1)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (book, recipe, at) in jobs {
        entries.push(AiRead {
            at,
            feature: "X-Ray",
            title: title_of(db, book.as_deref())?,
            book_id: book,
            read: "The whole book".to_owned(),
            why: format!("To build its X-Ray guide ({recipe}). Each fact stays hidden until you reach its chapter."),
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
    fn kavita_times_read_as_kotlin_reads_them() {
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

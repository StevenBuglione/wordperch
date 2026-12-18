//! The household Home edition (Kotlin `HomeEditions`, #99): each day's themed rows, from the calendar, the owner's
//! dates and the library's own genres and tags. Readers' Homes narrow an edition to what each may open.
//!
//! The household model's part (tagging books, writing titles, combining themes) is retired (D4, #271): an edition
//! is always the rules' one, and the `ai` setting can't be turned on without a model, which this server never has.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::{java, kotlin};

use super::books::{self, Labelled};
use super::calendar::{self, Active, OwnerDate};
use super::date::Date;
use super::shelves::{self, MAX_BOOKS, MIN_BOOKS};

/// Books an edition row offers; each reader's row keeps what they may open of them.
const POOL: usize = 40;
/// Books featured in an edition sort last for this many days.
const ROTATION_DAYS: i64 = 14;
const TITLE_MAX: usize = 40;

/// One themed row of an edition (`EditionRow`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    pub books: Vec<String>,
    #[serde(default)]
    pub lead: bool,
    #[serde(default)]
    pub pinned: bool,
}

/// The household Home for `day` (`Edition`): its themed rows in order, built from `source` `rules` or `model`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub day: String,
    pub source: String,
    pub rows: Vec<Row>,
}

/// The owner's Home controls (`HomeSettings`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ai: bool,
    /// The day of the edition Home keeps showing, or `None` to change daily.
    pub frozen: Option<String>,
    /// Themes and dates the owner turned off, in the order they were (a `LinkedHashSet`).
    pub off: Vec<String>,
    /// A theme or date that shows every day, first among the themes.
    pub pinned: Option<String>,
}

impl Settings {
    fn without(&mut self, id: &str) {
        self.off.retain(|o| o != id);
    }
}

/// The server's date now, in its own zone as `ZoneId.systemDefault()` reads it (`HomeEditions.today`).
pub fn today(now: i64) -> Date {
    Date::at(now, java::system_offset(now))
}

pub fn settings(db: &Connection) -> rusqlite::Result<Settings> {
    let body: Option<String> = db
        .query_row("SELECT body FROM home_setting WHERE id=1", [], |r| r.get(0))
        .optional()?;
    let mut s: Settings = body.and_then(|b| serde_json::from_str(&b).ok()).unwrap_or_default();
    let mut seen: Vec<String> = Vec::with_capacity(s.off.len());
    for id in std::mem::take(&mut s.off) {
        if !seen.contains(&id) {
            seen.push(id);
        }
    }
    s.off = seen;
    Ok(s)
}

pub fn save_settings(db: &Connection, value: &Settings) -> Result<()> {
    let body = serde_json::to_string(value).map_err(|_| Error::Internal("the Home settings could not be written"))?;
    db.execute(
        "INSERT INTO home_setting(id, body) VALUES(1, ?) ON CONFLICT(id) DO UPDATE SET body=excluded.body",
        [body],
    )?;
    Ok(())
}

/// The owner's dates, by start then title.
pub fn dates(db: &Connection) -> Result<Vec<OwnerDate>> {
    let rows: Vec<(String, String, String, String, String)> = db
        .prepare("SELECT id, title, starts, ends, words FROM home_date ORDER BY starts, title")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(id, title, starts, ends, words)| {
            let day = |t: &str| Date::parse(t).ok_or(Error::Internal("a Home date is not a date"));
            Ok(OwnerDate {
                id,
                title,
                starts: day(&starts)?,
                ends: day(&ends)?,
                words: serde_json::from_str(&words)
                    .map_err(|_| Error::Internal("a Home date's words are not a list"))?,
            })
        })
        .collect()
}

/// `addDate`'s checks: the title, window and words it keeps, or `invalid_home_date`.
fn checked(title: &str, starts: Date, ends: Date, words: &[String]) -> Result<(String, Vec<String>)> {
    let name = kotlin::trim(title).to_owned();
    let mut cleaned: Vec<String> = Vec::new();
    for w in words.iter().map(|w| kotlin::trim(w)).filter(|w| !w.is_empty()) {
        if !cleaned.iter().any(|c| c.to_lowercase() == w.to_lowercase()) {
            cleaned.push(w.to_owned());
        }
    }
    let control = |t: &str| t.chars().any(kotlin::is_iso_control);
    // Kotlin's `||` reaches `starts.plusDays(62)` only past the checks before it, and Java throws past the range.
    let too_long = || {
        starts
            .plus_or_thrown(62)
            .map(|last| last < ends)
            .map_err(Error::Unhandled)
    };
    if !(2..=TITLE_MAX).contains(&kotlin::utf16_len(&name))
        || control(&name)
        || ends < starts
        || too_long()?
        || cleaned.is_empty()
        || cleaned.len() > 8
        || cleaned.iter().any(|w| kotlin::utf16_len(w) > 40 || control(w))
    {
        return Err(Error::Failure("invalid_home_date"));
    }
    Ok((name, cleaned))
}

/// Adds the owner's date (`addDate`), or `invalid_home_date` for a title, window or words out of range.
pub fn add_date(db: &Connection, today: Date, input: (&str, Date, Date, &[String]), now: i64) -> Result<OwnerDate> {
    let (title, starts, ends, words) = input;
    let (name, cleaned) = checked(title, starts, ends, words)?;
    let id = format!("date-{}", &wordperch_accounts::uuid()?[..8]);
    let encoded = serde_json::to_string(&cleaned).map_err(|_| Error::Internal("the words could not be written"))?;
    db.execute(
        "INSERT INTO home_date(id, title, starts, ends, words, created_at) VALUES(?,?,?,?,?,?)",
        params![id, name, starts.to_string(), ends.to_string(), encoded, now],
    )?;
    forget(db, today, starts, Some(ends))?;
    Ok(OwnerDate {
        id,
        title: name,
        starts,
        ends,
        words: cleaned,
    })
}

/// Removes the owner's date (`removeDate`), or `home_date_not_found`.
pub fn remove_date(db: &Connection, today: Date, id: &str) -> Result<()> {
    let date = dates(db)?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or(Error::Failure("home_date_not_found"))?;
    db.execute("DELETE FROM home_date WHERE id=?", [id])?;
    let mut s = settings(db)?;
    if s.pinned.as_deref() == Some(id) || s.off.iter().any(|o| o == id) {
        s.pinned = s.pinned.filter(|p| p != id);
        s.without(id);
        save_settings(db, &s)?;
    }
    forget(db, today, date.starts, Some(date.ends))
}

/// Drops the editions from `from` (today at the earliest) to `to`, so a change to the controls shows today rather
/// than tomorrow. A frozen edition stays.
pub fn forget(db: &Connection, today: Date, from: Date, to: Option<Date>) -> Result<()> {
    let start = from.max(today).to_string();
    let frozen = settings(db)?.frozen;
    let to = to.map(|t| t.to_string());
    db.execute(
        "DELETE FROM home_edition WHERE day>=? AND (? IS NULL OR day<=?) AND (? IS NULL OR day<>?)",
        params![start, to, to, frozen, frozen],
    )?;
    db.execute(
        "DELETE FROM home_featured WHERE day>=? AND (? IS NULL OR day<>?)",
        params![start, frozen, frozen],
    )?;
    Ok(())
}

/// The edition for `day` (`forDay`): the frozen one while the owner keeps it, else the one saved for that day, else
/// one built now from the rules and saved.
pub fn for_day(db: &Connection, connection: &str, day: Date, now: i64) -> Result<Edition> {
    let s = settings(db)?;
    if let Some(frozen) = &s.frozen {
        let frozen = Date::parse(frozen).ok_or(Error::Internal("the frozen Home edition's day is not a date"))?;
        if let Some(kept) = stored(db, frozen)? {
            return Ok(kept);
        }
    }
    if let Some(kept) = stored(db, day)? {
        return Ok(kept);
    }
    let edition = rules(db, connection, day, &s)?;
    save(db, &edition, now)?;
    Ok(edition)
}

/// The edition saved for `day`; one that doesn't read is none.
pub fn stored(db: &Connection, day: Date) -> rusqlite::Result<Option<Edition>> {
    let body: Option<String> = db
        .query_row("SELECT body FROM home_edition WHERE day=?", [day.to_string()], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(body.and_then(|b| serde_json::from_str(&b).ok()))
}

/// What Home will show on `day`, without saving it.
pub fn preview(db: &Connection, connection: &str, day: Date) -> Result<Edition> {
    match stored(db, day)? {
        Some(kept) => Ok(kept),
        None => rules(db, connection, day, &settings(db)?),
    }
}

fn save(db: &Connection, edition: &Edition, now: i64) -> Result<()> {
    let frozen = settings(db)?.frozen;
    let body = serde_json::to_string(edition).map_err(|_| Error::Internal("the Home edition could not be written"))?;
    db.execute(
        "
                INSERT INTO home_edition(day, source, body, created_at) VALUES(?,?,?,?)
                ON CONFLICT(day) DO UPDATE SET source=excluded.source, body=excluded.body, created_at=excluded.created_at
            ",
        params![edition.day, edition.source, body, now],
    )?;
    db.execute("DELETE FROM home_featured WHERE day=?", [&edition.day])?;
    let mut featured: Vec<&String> = Vec::new();
    for id in edition.rows.iter().flat_map(|r| r.books.iter().take(MAX_BOOKS)) {
        if !featured.contains(&id) {
            featured.push(id);
        }
    }
    let mut insert = db.prepare("INSERT OR IGNORE INTO home_featured(book_id, day) VALUES(?,?)")?;
    for id in featured {
        insert.execute(params![id, edition.day])?;
    }
    // Old editions and their rotation go after two months.
    let day = Date::parse(&edition.day).ok_or(Error::Internal("a Home edition's day is not a date"))?;
    let old = day
        .plus(-60)
        .ok_or(Error::Internal("a Home edition's day is out of range"))?
        .to_string();
    db.execute(
        "DELETE FROM home_edition WHERE day<? AND (? IS NULL OR day<>?)",
        params![old, frozen, frozen],
    )?;
    db.execute("DELETE FROM home_featured WHERE day<?", [old])?;
    Ok(())
}

/// The day each book was last featured before `day`, within the rotation.
fn featured(db: &Connection, day: Date) -> Result<HashMap<String, String>> {
    let since = day
        .plus(-ROTATION_DAYS)
        .ok_or(Error::Internal("a Home edition's day is out of range"))?;
    let rows = db
        .prepare("SELECT book_id, max(day) FROM home_featured WHERE day<? AND day>=? GROUP BY book_id")?
        .query_map([day.to_string(), since.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Tags the household model once chose: none are made any more, but those kept still match.
fn model_tags(db: &Connection) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    db.prepare("SELECT book_id, tags FROM home_book_tags")?
        .query_map([], |r| {
            let tags: String = r.get(1)?;
            Ok((r.get(0)?, serde_json::from_str(&tags).unwrap_or_default()))
        })?
        .collect()
}

/// A theme with the books in the library it matches, rotated: the least recently featured first.
struct Candidate<'b> {
    active: Active,
    pinned: bool,
    books: Vec<&'b Labelled>,
}

fn candidates<'b>(db: &Connection, all: &'b [Labelled], day: Date, s: &Settings) -> Result<Vec<Candidate<'b>>> {
    let tags = model_tags(db)?;
    let owner = dates(db)?;
    let recent = featured(db, day)?;
    let pinned = s.pinned.as_deref().and_then(|p| calendar::pinned(p, day, &owner));
    let active = calendar::active(day, &owner, &s.off)
        .into_iter()
        .filter(|a| Some(a.id.as_str()) != s.pinned.as_deref());
    let none = Vec::new();
    let mut out = Vec::new();
    for a in pinned.into_iter().chain(active) {
        let mut matched: Vec<(&Labelled, i64)> = all
            .iter()
            .filter(|b| {
                let labels: Vec<String> = b.genres.iter().chain(&b.tags).cloned().collect();
                calendar::matches(&a.words, a.tag, &labels, tags.get(&b.id).unwrap_or(&none))
            })
            .map(|b| (b, shelves::key(&format!("{day}|{}|{}", a.id, b.id))))
            .collect();
        let last = |b: &Labelled| recent.get(&b.id).cloned().unwrap_or_default();
        matched.sort_by(|x, y| kotlin::compare(&last(x.0), &last(y.0)).then(x.1.cmp(&y.1)));
        if matched.len() >= MIN_BOOKS {
            out.push(Candidate {
                pinned: s.pinned.as_deref() == Some(a.id.as_str()),
                active: a,
                books: matched.into_iter().map(|(b, _)| b).collect(),
            });
        }
    }
    Ok(out)
}

/// The rules' edition: every theme in season with enough books, pinned first, then leading, dates, holidays and
/// seasons.
pub fn rules(db: &Connection, connection: &str, day: Date, s: &Settings) -> Result<Edition> {
    let all = books::household(db, connection)?;
    let mut found = candidates(db, &all, day, s)?;
    found.sort_by_key(|c| (!c.pinned, !c.active.lead));
    let rows = found
        .into_iter()
        .map(|c| Row {
            theme: c.active.id,
            title: c.active.title,
            why: c.active.why,
            accent: c.active.accent.to_owned(),
            books: c.books.iter().take(POOL).map(|b| b.id.clone()).collect(),
            lead: c.active.lead,
            pinned: c.pinned,
        })
        .collect();
    Ok(Edition {
        day: day.to_string(),
        source: "rules".into(),
        rows,
    })
}

/// The hourly work (`HomeEditions.run`) without the retired model: today's edition once, and tomorrow's while it is
/// missing or the owner's `ai` setting, which only a model could have set, asks for it again.
pub fn run(db: &Connection, connection: &str, today: Date, now: i64) -> Result<()> {
    let s = settings(db)?;
    if s.frozen.is_some() {
        return Ok(());
    }
    if stored(db, today)?.is_none() {
        let edition = rules(db, connection, today, &s)?;
        save(db, &edition, now)?;
    }
    let tomorrow = today.after(1);
    let next = stored(db, tomorrow)?;
    if next.as_ref().is_none_or(|n| n.source == "rules" && s.ai) {
        let edition = match next {
            Some(kept) => kept,
            None => rules(db, connection, tomorrow, &s)?,
        };
        save(db, &edition, now)?;
    }
    Ok(())
}

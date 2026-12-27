mod service;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_core::language::Language;
use wordperch_core::{java, utf16};
use wordperch_store::{Error, Result};

use super::books::{self, Labelled};
use super::calendar::{self, Active, DateDraft, OwnerDate};
use super::date::Date;
use super::shelves::{self, MAX_BOOKS, MIN_BOOKS};
pub use wordperch_library_api::home::editions::{Edition, Row};

const POOL: usize = 40;
const ROTATION_DAYS: i64 = 14;
const TITLE_MAX: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub holidays: bool,
    pub frozen: Option<String>,
    pub off: Vec<String>,
    pub pinned: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            holidays: true,
            frozen: None,
            off: Vec::new(),
            pinned: None,
        }
    }
}

impl Settings {
    fn without(&mut self, id: &str) {
        self.off.retain(|o| o != id);
    }
}

pub fn today(now: i64) -> Date {
    Date::at(now, java::system_offset(now))
}

pub fn settings(db: &Connection) -> rusqlite::Result<Settings> {
    let body: Option<String> = db
        .query_row_cached("SELECT body FROM home_setting WHERE id=1", [], |r| r.get(0))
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

pub fn dates(db: &Connection) -> Result<Vec<OwnerDate>> {
    let rows: Vec<(String, String, String, String, String, bool)> = db
        .prepare_cached("SELECT id, title, starts, ends, words, yearly FROM home_date ORDER BY starts, title")?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(id, title, starts, ends, words, yearly)| {
            let day = |t: &str| Date::parse(t).ok_or(Error::Internal("a Home date is not a date"));
            Ok(OwnerDate {
                id,
                title,
                starts: day(&starts)?,
                ends: day(&ends)?,
                words: serde_json::from_str(&words)
                    .map_err(|_| Error::Internal("a Home date's words are not a list"))?,
                yearly,
            })
        })
        .collect()
}

fn checked(draft: DateDraft<'_>) -> Result<(String, Option<Vec<String>>)> {
    let DateDraft { starts, ends, .. } = draft;
    let words = draft.words.unwrap_or_default();
    let name = utf16::trim(draft.title).to_owned();
    let mut cleaned: Vec<String> = Vec::new();
    for w in words.iter().map(|w| utf16::trim(w)).filter(|w| !w.is_empty()) {
        if !cleaned.iter().any(|c| c.to_lowercase() == w.to_lowercase()) {
            cleaned.push(w.to_owned());
        }
    }
    let control = |t: &str| t.chars().any(utf16::is_iso_control);
    let too_long = || {
        starts
            .plus_or_thrown(62)
            .map(|last| last < ends)
            .map_err(Error::Unhandled)
    };
    if !(2..=TITLE_MAX).contains(&utf16::utf16_len(&name))
        || control(&name)
        || ends < starts
        || too_long()?
        || draft.words.is_some() && cleaned.is_empty()
        || cleaned.len() > 8
        || cleaned.iter().any(|w| utf16::utf16_len(w) > 40 || control(w))
    {
        return Err(Error::Failure("invalid_home_date"));
    }
    Ok((name, draft.words.map(|_| cleaned)))
}

fn encoded(words: &[String]) -> Result<String> {
    serde_json::to_string(words).map_err(|_| Error::Internal("the words could not be written"))
}

fn forget_date(db: &Connection, today: Date, date: &OwnerDate) -> Result<()> {
    forget(db, today, date.starts, (!date.yearly).then_some(date.ends))
}

pub fn add_date(db: &Connection, today: Date, draft: DateDraft<'_>, now: i64) -> Result<OwnerDate> {
    let (title, words) = checked(draft)?;
    let date = OwnerDate {
        id: format!("date-{}", &wordperch_store::uuid()?[..8]),
        title,
        starts: draft.starts,
        ends: draft.ends,
        words: words.unwrap_or_default(),
        yearly: draft.yearly,
    };
    db.execute(
        "INSERT INTO home_date(id, title, starts, ends, words, yearly, created_at) VALUES(?,?,?,?,?,?,?)",
        params![
            date.id,
            date.title,
            date.starts.to_string(),
            date.ends.to_string(),
            encoded(&date.words)?,
            date.yearly,
            now
        ],
    )?;
    forget_date(db, today, &date)?;
    Ok(date)
}

pub fn change_date(db: &Connection, today: Date, id: &str, draft: DateDraft<'_>) -> Result<()> {
    let before = dates(db)?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or(Error::Failure("home_date_not_found"))?;
    let (title, words) = checked(draft)?;
    let after = OwnerDate {
        id: before.id.clone(),
        title,
        starts: draft.starts,
        ends: draft.ends,
        words: words.unwrap_or_else(|| before.words.clone()),
        yearly: draft.yearly,
    };
    db.execute(
        "UPDATE home_date SET title=?, starts=?, ends=?, words=?, yearly=? WHERE id=?",
        params![
            after.title,
            after.starts.to_string(),
            after.ends.to_string(),
            encoded(&after.words)?,
            after.yearly,
            id
        ],
    )?;
    let mut s = settings(db)?;
    if s.off.iter().any(|o| o == id) {
        s.without(id);
        save_settings(db, &s)?;
    }
    forget_date(db, today, &before)?;
    forget_date(db, today, &after)
}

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
    forget_date(db, today, &date)
}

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

pub fn kept(db: &Connection, day: Date) -> Result<Option<Edition>> {
    if let Some(frozen) = &settings(db)?.frozen {
        let frozen = Date::parse(frozen).ok_or(Error::Internal("the frozen Home edition's day is not a date"))?;
        if let Some(kept) = stored(db, frozen)? {
            return Ok(Some(kept));
        }
    }
    Ok(stored(db, day)?)
}

pub fn for_day(db: &Connection, connection: &str, day: Date, now: i64) -> Result<Edition> {
    if let Some(kept) = kept(db, day)? {
        return Ok(kept);
    }
    let edition = rules(db, connection, day, &settings(db)?)?;
    save(db, &edition, now)?;
    Ok(edition)
}

pub fn said(db: &Connection, mut edition: Edition, language: Language) -> Result<Edition> {
    let Some(day) = Date::parse(&edition.day).filter(|_| language != Language::English) else {
        return Ok(edition);
    };
    let owner = dates(db)?;
    let active = calendar::active(day, &owner, &[], language);
    for row in &mut edition.rows {
        let pinned = row.pinned.then(|| calendar::pinned(&row.theme, day, &owner, language));
        let found = pinned.flatten();
        if let Some(now) = found.as_ref().or_else(|| active.iter().find(|a| a.id == row.theme)) {
            row.title.clone_from(&now.title);
            row.why.clone_from(&now.why);
        }
    }
    Ok(edition)
}

pub fn stored(db: &Connection, day: Date) -> rusqlite::Result<Option<Edition>> {
    let body: Option<String> = db
        .query_row_cached("SELECT body FROM home_edition WHERE day=?", [day.to_string()], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(body.and_then(|b| serde_json::from_str(&b).ok()))
}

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
    let mut insert = db.prepare_cached("INSERT OR IGNORE INTO home_featured(book_id, day) VALUES(?,?)")?;
    for id in featured {
        insert.execute(params![id, edition.day])?;
    }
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

fn featured(db: &Connection, day: Date) -> Result<HashMap<String, String>> {
    let since = day
        .plus(-ROTATION_DAYS)
        .ok_or(Error::Internal("a Home edition's day is out of range"))?;
    let rows = db
        .prepare_cached("SELECT book_id, max(day) FROM home_featured WHERE day<? AND day>=? GROUP BY book_id")?
        .query_map([day.to_string(), since.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn model_tags(db: &Connection) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    db.prepare_cached("SELECT book_id, tags FROM home_book_tags")?
        .query_map([], |r| {
            let tags: String = r.get(1)?;
            Ok((r.get(0)?, serde_json::from_str(&tags).unwrap_or_default()))
        })?
        .collect()
}

struct Candidate<'b> {
    active: Active,
    pinned: bool,
    books: Vec<&'b Labelled>,
}

fn candidates<'b>(db: &Connection, all: &'b [Labelled], day: Date, s: &Settings) -> Result<Vec<Candidate<'b>>> {
    let tags = model_tags(db)?;
    let owner = dates(db)?;
    let recent = featured(db, day)?;
    let kept = |id: &str| s.holidays || !calendar::HOLIDAYS.contains(&id);
    let pinned = s.pinned.as_deref().filter(|p| kept(p));
    let pinned = pinned.and_then(|p| calendar::pinned(p, day, &owner, Language::English));
    let active = calendar::active(day, &owner, &s.off, Language::English)
        .into_iter()
        .filter(|a| Some(a.id.as_str()) != s.pinned.as_deref() && kept(&a.id));
    let none = Vec::new();
    let mut out = Vec::new();
    for a in pinned.into_iter().chain(active) {
        let fits = |b: &&Labelled| {
            let labels: Vec<String> = b.genres.iter().chain(&b.tags).cloned().collect();
            calendar::matches(&a.words, a.tag, &labels, tags.get(&b.id).unwrap_or(&none))
        };
        let mut fitting: Vec<&Labelled> = all.iter().filter(fits).collect();
        if a.any && fitting.len() < MIN_BOOKS {
            fitting = all.iter().collect();
        }
        let mut matched: Vec<(&Labelled, i64)> = fitting
            .into_iter()
            .map(|b| (b, shelves::key(&format!("{day}|{}|{}", a.id, b.id))))
            .collect();
        let last = |b: &Labelled| recent.get(&b.id).cloned().unwrap_or_default();
        matched.sort_by(|x, y| utf16::compare(&last(x.0), &last(y.0)).then(x.1.cmp(&y.1)));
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
    if stored(db, tomorrow)?.is_none() {
        let edition = rules(db, connection, tomorrow, &s)?;
        save(db, &edition, now)?;
    }
    Ok(())
}

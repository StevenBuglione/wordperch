//! A reader's Inbox, newest first (Kotlin `ReaderAccountStore.inbox`, with the chapter reach `Library.inboxFor` gives
//! it): books added in the last month, X-Ray guides published for books the reader started, the admin's answers to
//! what they sent, what was kept for them (replies held back until they reach a chapter, loan notes) and notes
//! started on another device. Each kind is left out when the reader turned it off in Notifications, and only books
//! the caller's `visible` passes are named.
//!
//! Everything comes from the database: the X-Ray's readiness is its published `enrichment_field_revision` rows.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _};
use serde::Serialize;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_domain::reading::ConfirmedRange;
use wordperch_domain::reading::reach::{ConfirmedReach, EvidenceSection};
use wordperch_library::catalog::title;
use wordperch_library::inbox::SEEN;
use wordperch_library::notes;

use crate::account;

const DAY: i64 = 86_400;
/// How far back a new book is news.
const MONTH: i64 = 30 * DAY;
/// How many items the Inbox shows.
const NEWEST: usize = 60;
/// A day that brought more books than this is one piece of news.
const MANY: usize = 3;
/// Sections shorter than this are front or back matter, not chapters (Kotlin `CHAPTER_MIN_CHARS`).
const CHAPTER_MIN_CHARS: usize = 1000;

/// `InboxItem`, every field written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub book_id: Option<String>,
    pub at: i64,
    pub unread: bool,
    /// The chapter the reader has to reach before the words show.
    pub waits_for: Option<i32>,
}

/// `Inbox`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inbox {
    pub items: Vec<Item>,
    pub unread: usize,
}

/// Of the books asked about, the ones the reader may see now.
pub type Visible<'a> = dyn FnMut(&[String]) -> Result<HashSet<String>> + 'a;

/// What the Inbox reads for one reader.
struct News<'a, 'v> {
    db: &'a Connection,
    principal: &'a str,
    seen: i64,
    visible: &'a mut Visible<'v>,
    items: Vec<Item>,
}

impl News<'_, '_> {
    fn add(&mut self, id: String, kind: &str, title: String, body: String, book: Option<String>, at: i64) {
        self.items.push(Item {
            id,
            kind: kind.to_owned(),
            title,
            body,
            book_id: book,
            at,
            unread: at > self.seen,
            waits_for: None,
        });
    }
}

/// The reader's news at `now`, newest first, at most 60, with how many are newer than their last look.
pub fn inbox(db: &Connection, principal: &str, now: i64, visible: &mut Visible<'_>) -> Result<Inbox> {
    let prefs = account::preferences(db, principal)?;
    let on = |name: &str| prefs.values.get(name).and_then(|v| v.as_str()) != Some("off");
    let seen = db
        .query_row(
            "SELECT value FROM reader_preference WHERE principal_id=? AND name=?",
            [principal, SEEN],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .and_then(|v| kotlin::to_long(&v).ok().flatten())
        .unwrap_or(0);
    let mut news = News {
        db,
        principal,
        seen,
        visible,
        items: Vec::new(),
    };
    if on("notify.newBooks") {
        new_books(&mut news, now)?;
    }
    if on("notify.xray") {
        xrays(&mut news)?;
    }
    let admin = on("notify.admin");
    if admin {
        answers(&mut news)?;
    }
    kept(&mut news, admin)?;
    drafts(&mut news)?;
    let mut items = news.items;
    // Stable, as Kotlin's `sortedByDescending`: items of the same second keep the order they were found in.
    items.sort_by_key(|i| std::cmp::Reverse(i.at));
    items.truncate(NEWEST);
    let unread = items.iter().filter(|i| i.unread).count();
    Ok(Inbox { items, unread })
}

/// A book added lately: its ID, title and when.
type Added = (String, String, i64);

/// Books added in the last month; a day that brought many is one item.
fn new_books(news: &mut News<'_, '_>, now: i64) -> Result<()> {
    let month = now - MONTH;
    let mut added: Vec<Added> = Vec::new();
    let rows = news
        .db
        .prepare("SELECT book_id, title, added_at FROM catalog_book WHERE readable=1 ORDER BY added_at DESC LIMIT 400")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name, at) in rows {
        let at = wordperch_domain::reading::kavita::kavita_time(at.as_deref());
        if at >= month {
            // Kotlin writes a missing title into its text as `null`.
            added.push((id, name.unwrap_or_else(|| "null".to_owned()), at));
        }
    }
    let ids: Vec<String> = added.iter().map(|b| b.0.clone()).collect();
    let allowed = (news.visible)(&ids)?;
    added.retain(|b| allowed.contains(&b.0));
    // `groupBy`: each day in the order its first book came.
    let mut days: Vec<(i64, Vec<Added>)> = Vec::new();
    for book in added {
        let day = book.2 / DAY;
        match days.iter_mut().find(|(d, _)| *d == day) {
            Some((_, books)) => books.push(book),
            None => days.push((day, vec![book])),
        }
    }
    for (day, books) in days {
        if books.len() > MANY {
            // `maxBy`: the first of the newest.
            let first = books
                .iter()
                .fold(&books[0], |best, b| if b.2 > best.2 { b } else { best });
            news.add(
                format!("books-{day}"),
                "books",
                format!("{} new books on your server", books.len()),
                format!("Including {}. Added by your server's admin.", first.1),
                Some(first.0.clone()),
                first.2,
            );
        } else {
            for (id, name, at) in books {
                let item = (format!("book-{id}"), format!("{name} is in your library"));
                news.add(item.0, "book", item.1, "Added to your server.".to_owned(), Some(id), at);
            }
        }
    }
    Ok(())
}

/// The books the reader started, here or in Kavita's reader.
fn started(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
    let mut books: Vec<String> = Vec::new();
    for sql in [
        "SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?",
        "SELECT b.book_id FROM catalog_progress p JOIN catalog_book b ON b.connection_id=p.connection_id
           AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
         WHERE p.principal_id=? AND p.pages_read > 0",
    ] {
        for book in db.prepare(sql)?.query_map([principal], |r| r.get::<_, String>(0))? {
            let book = book?;
            if !books.contains(&book) {
                books.push(book);
            }
        }
    }
    Ok(books)
}

/// X-Ray guides published for books the reader started.
fn xrays(news: &mut News<'_, '_>) -> Result<()> {
    let books = started(news.db, news.principal)?;
    let started = (news.visible)(&books)?;
    if started.is_empty() {
        return Ok(());
    }
    let ready = news
        .db
        .prepare(
            "SELECT e.series_id, MIN(f.created_at) FROM enrichment_field_revision f JOIN reading_edition e ON e.id=f.edition_id
             WHERE f.review_state='published' AND (f.audience='shared' OR f.owner_principal_id=?) GROUP BY e.series_id",
        )?
        .query_map([news.principal], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0)))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (book, at) in ready {
        if !started.contains(&book) {
            continue;
        }
        let name = title(news.db, &book)?;
        news.add(
            format!("xray-{book}"),
            "xray",
            format!("{name}'s X-Ray is ready"),
            "People, places and recaps, up to where you are.".to_owned(),
            Some(book),
            at,
        );
    }
    Ok(())
}

/// What the reader sent that the admin read or dealt with without a written answer.
fn answers(news: &mut News<'_, '_>) -> Result<()> {
    let rows = news
        .db
        .prepare(
            "SELECT id, kind, body, state, updated_at FROM reader_feedback
             WHERE principal_id=? AND state<>'new' AND updated_at IS NOT NULL AND reply IS NULL",
        )?
        .query_map([news.principal], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, kind, body, state, at) in rows {
        let what = match kind.as_deref() {
            Some("idea") => "idea",
            Some("problem") => "problem report",
            _ => "book report",
        };
        let done = state.as_deref() == Some("done");
        let title = if done {
            format!("Your admin dealt with your {what}")
        } else {
            format!("Your admin read your {what}")
        };
        news.add(
            format!("admin-{id}"),
            "admin",
            title,
            format!("\u{201c}{}\u{201d}", kotlin::take(&body, 120)),
            None,
            at,
        );
    }
    Ok(())
}

/// A `reader_inbox_item` row.
struct Kept {
    id: String,
    kind: String,
    title: String,
    body: String,
    book: Option<String>,
    boundary: Option<i32>,
    at: i64,
}

/// What was kept for the reader: replies and the like, each held back until they reach its chapter. A note about a
/// loan always shows; it opens the book only while the reader may.
fn kept(news: &mut News<'_, '_>, admin: bool) -> Result<()> {
    let kept = news
        .db
        .prepare(
            "SELECT id, kind, title, body, book_id, spoiler_chapter, created_at FROM reader_inbox_item
             WHERE principal_id=? ORDER BY created_at DESC LIMIT 100",
        )?
        .query_map([news.principal], |r| {
            Ok(Kept {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                book: r.get(4)?,
                boundary: r.get(5)?,
                at: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let books: Vec<String> = kept.iter().filter_map(|k| k.book.clone()).collect();
    let visible = (news.visible)(&books)?;
    for k in kept {
        let shown = k.book.as_ref().is_some_and(|b| visible.contains(b));
        let book = if k.kind == "loan" && !shown { None } else { k.book };
        if book.is_some() && !shown {
            continue;
        }
        if !admin && k.kind != "loan" {
            continue;
        }
        let item = match (k.boundary, &book) {
            (Some(boundary), Some(b)) => held(news, b, boundary)?,
            (Some(_), None) => return Err(Error::Internal("a reply held to a chapter names no book")),
            (None, _) => None,
        };
        let unread = k.at > news.seen;
        let id = format!("kept-{}", k.id);
        news.items.push(match item {
            None => Item {
                id,
                kind: k.kind,
                title: k.title,
                body: k.body,
                book_id: book,
                at: k.at,
                unread,
                waits_for: None,
            },
            Some((title, body, boundary)) => Item {
                id,
                kind: k.kind,
                title,
                body,
                book_id: book,
                at: k.at,
                unread,
                waits_for: Some(boundary),
            },
        });
    }
    Ok(())
}

/// What a reply held to Chapter `boundary` of `book` says while the reader hasn't reached it here; `None` once they
/// have.
fn held(news: &News<'_, '_>, book: &str, boundary: i32) -> Result<Option<(String, String, i32)>> {
    let chapters = chapters(news.db, news.principal, book)?;
    if chapters.is_some_and(|(read, _)| read >= boundary) {
        return Ok(None);
    }
    let why = if chapters.is_some_and(|(_, place)| place >= boundary) {
        format!(
            "Your place is past Chapter {boundary}, but WordPerch hasn't seen you read that far here. In the book's X-Ray, Count up to my place opens it."
        )
    } else {
        let name = title(news.db, book)?;
        format!("It talks about {name} up to Chapter {boundary}, so it opens when you get there.")
    };
    Ok(Some((format!("A reply waits for Chapter {boundary}"), why, boundary)))
}

/// Notes the reader started on another device, such as one spoken to the TV, to finish here.
fn drafts(news: &mut News<'_, '_>) -> Result<()> {
    let drafts = notes::drafts(news.db, news.principal)?;
    let books: Vec<String> = drafts.iter().map(|d| d.book_id.clone()).collect();
    let visible = (news.visible)(&books)?;
    for d in drafts {
        if !visible.contains(&d.book_id) {
            continue;
        }
        let chapter = d.chapter.map_or_else(String::new, |c| format!("Chapter {c} of "));
        let place = format!("{chapter}{}", title(news.db, &d.book_id)?);
        let body = if kotlin::is_blank(&d.body) {
            format!("A note at {place}, still to write.")
        } else {
            format!("\u{201c}{}\u{201d}, at {place}.", kotlin::take(&d.body, 160))
        };
        let from = d.from_device.as_deref().unwrap_or("another device");
        news.add(
            format!("draft-{}", d.id),
            "draft",
            format!("Finish your note from {from}"),
            body,
            Some(d.book_id),
            d.created_at,
        );
    }
    Ok(())
}

/// How far the reader has read `book` here, by chapter: the chapter their gap-free reading reaches, and the further
/// of that and their saved place's. Every chapter (`i32::MAX`) once the whole book is read; `None` when the book has
/// no edition. A chapter counts chapter-length sections from 1, as Kotlin's `askScope(…).upTo` does; a place in no
/// section is chapter 0.
pub fn chapters(db: &Connection, principal: &str, book: &str) -> Result<Option<(i32, i32)>> {
    // `loadEditionSummaries`: the edition with the reader's saved place, else the newest.
    let edition: Option<String> = db
        .query_row(
            "SELECT e.id FROM reading_edition e
             LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
             WHERE e.series_id = ? ORDER BY (e.text_version = 'wp-pdf-text-1'), (c.revision IS NOT NULL) DESC, e.rowid DESC LIMIT 1",
            [principal, book],
            |r| r.get(0),
        )
        .optional()?;
    let Some(edition) = edition else {
        return Ok(None);
    };
    let reach = reach(db, principal, &edition)?;
    if reach.done() {
        return Ok(Some((i32::MAX, i32::MAX)));
    }
    let sections: Vec<(String, usize)> = db
        .prepare("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([&edition], |r| {
            let text: Option<String> = r.get(1)?;
            Ok((r.get(0)?, text.map_or(0, |t| kotlin::utf16_len(&t))))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let read = reach.place().and_then(|p| up_to(&sections, &p.href)).unwrap_or(0);
    let saved: Option<String> = db
        .query_row(
            "SELECT href FROM reading_checkpoint WHERE principal_id=? AND edition_id=?",
            [principal, &edition],
            |r| r.get(0),
        )
        .optional()?;
    let place = match saved {
        Some(href) => up_to(&sections, &href).unwrap_or(0),
        None => read,
    };
    Ok(Some((read, read.max(place))))
}

/// The chapter `href` is in (`askScope(…).upTo`); `None` for a section the edition hasn't.
fn up_to(sections: &[(String, usize)], href: &str) -> Option<i32> {
    if !sections.iter().any(|(h, _)| h == href) {
        return None;
    }
    let mut chapter = 0;
    for (h, length) in sections {
        if *length >= CHAPTER_MIN_CHARS {
            chapter += 1;
        }
        if h == href {
            break;
        }
    }
    Some(chapter.max(1))
}

/// `confirmedReach`: how far the reader's gap-free reading of `edition` reaches.
fn reach(db: &Connection, principal: &str, edition: &str) -> Result<ConfirmedReach> {
    let sections = db
        .prepare(
            "SELECT href, max(end_utf16) FROM reading_block WHERE edition_id=? GROUP BY href ORDER BY min(spine_index)",
        )?
        .query_map([edition], |r| {
            Ok(EvidenceSection {
                href: r.get(0)?,
                end: r.get::<_, Option<i32>>(1)?.unwrap_or(0),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let ranges = db
        .prepare(
            "SELECT href, start_utf16, end_utf16 FROM confirmed_reading_range WHERE principal_id=? AND edition_id=?",
        )?
        .query_map([principal, edition], |r| {
            Ok(ConfirmedRange {
                href: r.get(0)?,
                start: r.get(1)?,
                end: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ConfirmedReach::of(sections, &ranges, |href| {
        db.query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .map(Option::unwrap_or_default)
        .ok_or(Error::Failure("invalid_anchor"))
    })
}

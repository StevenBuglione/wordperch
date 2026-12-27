mod service;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_core::language::Language;
use wordperch_core::reading::ConfirmedRange;
use wordperch_core::reading::reach::{ConfirmedReach, EvidenceSection};
use wordperch_core::utf16;
use wordperch_library_api::inbox::told::{Matter, Reaches, Told, Words};
use wordperch_library_api::inbox::{ACCOUNT, ACCOUNT_NEW_SECONDS, BODY_UNITS, SEEN, TITLE_UNITS, seen_on};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

use crate::account;
use crate::called::Called;
pub use wordperch_reading_api::inbox::{Inbox, Item, Visible};

const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const NEWEST: usize = 60;
const MANY: usize = 3;
const SECURITY: &str = "security";
const HELPER: &str = "helper";
const CHAPTER_MIN_CHARS: usize = 1000;

struct News<'a, 'v> {
    db: &'a Connection,
    principal: &'a str,
    language: Language,
    seen: i64,
    account_new_after: i64,
    visible: &'a mut Visible<'v, Error>,
    items: Vec<Item>,
    account: Vec<Item>,
}

impl News<'_, '_> {
    fn add(&mut self, id: String, kind: &str, told: &Told, book: Option<String>, at: i64) {
        let words = told.words(self.language);
        self.items.push(Item {
            id,
            kind: kind.to_owned(),
            title: words.title,
            body: words.body,
            book_id: book,
            at,
            unread: at > self.seen,
            waits_for: None,
            device_id: None,
            helper_id: None,
        });
    }
}

fn seen_at(db: &Connection, principal: &str, name: &str) -> Result<i64> {
    Ok(db
        .query_row_cached(
            "SELECT value FROM reader_preference WHERE principal_id=? AND name=?",
            [principal, name],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .and_then(|v| utf16::to_long(&v))
        .unwrap_or(0))
}

pub fn inbox<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    device: Option<&str>,
    language: Language,
    now: i64,
    visible: &mut Visible<'_, Error>,
) -> Result<Inbox> {
    let prefs = account::preferences(db, principal)?;
    let on = |name: &str| prefs.values.get(name).and_then(|v| v.as_str()) != Some("off");
    let seen = seen_at(db, principal, SEEN)?;
    let seen_here = match device {
        Some(device) => seen_at(db, principal, &seen_on(device))?,
        None => seen,
    };
    let mut news = News {
        db,
        principal,
        language,
        seen,
        account_new_after: seen_here.max(now - ACCOUNT_NEW_SECONDS),
        visible,
        items: Vec::new(),
        account: Vec::new(),
    };
    if on("notify.newBooks") {
        new_books(&mut news, now)?;
    }
    if on("notify.xray") {
        xrays::<L>(&mut news)?;
    }
    let admin = on("notify.admin");
    if admin {
        answers(&mut news)?;
    }
    kept::<L>(&mut news, admin, on("notify.helpers"))?;
    drafts::<L>(&mut news)?;
    let mut items = std::mem::take(&mut news.items);
    items.sort_by_key(|i| std::cmp::Reverse(i.at));
    items.truncate(NEWEST.saturating_sub(news.account.len()));
    items.append(&mut news.account);
    items.sort_by_key(|i| std::cmp::Reverse(i.at));
    let unread = items.iter().filter(|i| i.unread).count();
    Ok(Inbox { items, unread })
}

type Added = (String, String, i64);

fn new_books(news: &mut News<'_, '_>, now: i64) -> Result<()> {
    let month = now - MONTH;
    let mut added: Vec<Added> = Vec::new();
    let rows = news
        .db
        .prepare_cached(
            "SELECT b.book_id, b.title, b.added_at FROM catalog_book b WHERE b.readable=1
             AND NOT EXISTS (SELECT 1 FROM private_copy own WHERE own.id=b.copy_id)
             AND NOT EXISTS (SELECT 1 FROM added_copy a WHERE a.id=b.copy_id AND a.reader_id=?)
             ORDER BY b.added_at DESC LIMIT 400",
        )?
        .query_map([news.principal], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name, at) in rows {
        let at = wordperch_core::reading::kavita::kavita_time(at.as_deref());
        if at >= month {
            added.push((id, name.unwrap_or_else(|| "null".to_owned()), at));
        }
    }
    let ids: Vec<String> = added.iter().map(|b| b.0.clone()).collect();
    let allowed = (news.visible)(&ids)?;
    added.retain(|b| allowed.contains(&b.0));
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
            let Some(first) = books.iter().reduce(|best, b| if b.2 > best.2 { b } else { best }) else {
                continue;
            };
            news.add(
                format!("books-{day}"),
                "books",
                &Told::BooksAdded {
                    count: books.len(),
                    first: first.1.clone(),
                },
                Some(first.0.clone()),
                first.2,
            );
        } else {
            for (id, name, at) in books {
                let told = Told::BookAdded { title: name };
                news.add(format!("book-{id}"), "book", &told, Some(id), at);
            }
        }
    }
    Ok(())
}

fn started(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
    let mut books: Vec<String> = Vec::new();
    for sql in [
        "SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?",
        "SELECT b.book_id FROM catalog_progress p JOIN catalog_book b ON b.connection_id=p.connection_id
           AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
         WHERE p.principal_id=? AND p.pages_read > 0",
    ] {
        for book in db
            .prepare_cached(sql)?
            .query_map([principal], |r| r.get::<_, String>(0))?
        {
            let book = book?;
            if !books.contains(&book) {
                books.push(book);
            }
        }
    }
    Ok(books)
}

fn xrays<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(news: &mut News<'_, '_>) -> Result<()> {
    let books = started(news.db, news.principal)?;
    let started = (news.visible)(&books)?;
    if started.is_empty() {
        return Ok(());
    }
    let ready = news
        .db
        .prepare_cached(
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
        let told = Told::XrayReady {
            title: L::book_title(news.db, &book)?,
        };
        news.add(format!("xray-{book}"), "xray", &told, Some(book), at);
    }
    Ok(())
}

fn answers(news: &mut News<'_, '_>) -> Result<()> {
    let rows = news
        .db
        .prepare_cached(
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
        let about = match kind.as_deref() {
            Some("idea") => Matter::Idea,
            Some("problem") => Matter::Problem,
            _ => Matter::Book(None),
        };
        let told = Told::Looked {
            about,
            done: state.as_deref() == Some("done"),
            said: utf16::take(&body, 120).into_owned(),
        };
        news.add(format!("admin-{id}"), "admin", &told, None, at);
    }
    Ok(())
}

struct Kept {
    id: String,
    kind: String,
    title: String,
    body: String,
    book: Option<String>,
    boundary: Option<i32>,
    at: i64,
    source: String,
}

impl Kept {
    fn spoken(mut self, facts: Option<&str>, language: Language) -> Self {
        if let Some(told) = facts.and_then(Told::read) {
            let words = told.words(language);
            self.title = utf16::take(&words.title, TITLE_UNITS).into_owned();
            self.body = utf16::take(&words.body, BODY_UNITS).into_owned();
        }
        self
    }
}

fn told(kept: Kept, book: Option<String>, held: Option<(Words, i32)>, seen: i64) -> Item {
    let about = |kind: &str| {
        let named = kept.source.split_once(':').filter(|_| kept.kind == kind);
        named.map(|(_, id)| id.to_owned())
    };
    let (device_id, helper_id) = (about(SECURITY), about(HELPER));
    let (title, body, waits_for) = match held {
        None => (kept.title, kept.body, None),
        Some((words, boundary)) => (words.title, words.body, Some(boundary)),
    };
    Item {
        id: format!("kept-{}", kept.id),
        kind: kept.kind,
        title,
        body,
        book_id: book,
        at: kept.at,
        unread: kept.at > seen,
        waits_for,
        device_id,
        helper_id,
    }
}

fn kept<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    news: &mut News<'_, '_>,
    admin: bool,
    helpers: bool,
) -> Result<()> {
    let language = news.language;
    let kept = news
        .db
        .prepare_cached(
            "SELECT id, kind, title, body, book_id, spoiler_chapter, created_at, source, facts FROM reader_inbox_item
             WHERE principal_id=? ORDER BY source GLOB 'account:*' DESC, created_at DESC, rowid DESC LIMIT 100",
        )?
        .query_map([news.principal], |r| {
            let kept = Kept {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                book: r.get(4)?,
                boundary: r.get(5)?,
                at: r.get(6)?,
                source: r.get(7)?,
            };
            Ok(kept.spoken(r.get::<_, Option<String>>(8)?.as_deref(), language))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let books: Vec<String> = kept.iter().filter_map(|k| k.book.clone()).collect();
    let visible = (news.visible)(&books)?;
    for mut k in kept {
        if k.kind == SECURITY && k.source.split_once(':').is_some_and(|(about, _)| about == ACCOUNT) {
            news.account.push(Item {
                id: format!("kept-{}", k.id),
                kind: k.kind,
                title: k.title,
                body: k.body,
                book_id: None,
                at: k.at,
                unread: k.at > news.account_new_after,
                waits_for: None,
                device_id: None,
                helper_id: None,
            });
            continue;
        }
        let shown = k.book.as_ref().is_some_and(|b| visible.contains(b));
        let book = if k.kind == "loan" && !shown {
            None
        } else {
            k.book.take()
        };
        if book.is_some() && !shown {
            continue;
        }
        let wanted = match k.kind.as_str() {
            "loan" | SECURITY => true,
            HELPER => helpers,
            _ => admin,
        };
        if !wanted {
            continue;
        }
        let item = match (k.boundary, &book) {
            (Some(boundary), Some(b)) => held::<L>(news, b, boundary)?,
            (Some(_), None) => return Err(Error::Internal("a reply held to a chapter names no book")),
            (None, _) => None,
        };
        let item = told(k, book, item, news.seen);
        news.items.push(item);
    }
    Ok(())
}

fn held<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    news: &News<'_, '_>,
    book: &str,
    boundary: i32,
) -> Result<Option<(Words, i32)>> {
    let chapters = chapters(news.db, news.principal, book)?;
    if chapters.is_some_and(|(read, _)| read >= boundary) {
        return Ok(None);
    }
    let unnumbered = match edition(news.db, news.principal, book)? {
        Some(edition) => crate::printed::only_named(news.db, &edition)?,
        None => false,
    };
    let reaches = if chapters.is_some_and(|(_, place)| place >= boundary) {
        Reaches::PlaceIsPast
    } else {
        Reaches::NotYet {
            title: L::book_title(news.db, book)?,
        }
    };
    let waits = Told::ReplyWaits {
        chapter: (!unnumbered).then_some(boundary),
        reaches,
    };
    Ok(Some((waits.words(news.language), boundary)))
}

fn drafts<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(news: &mut News<'_, '_>) -> Result<()> {
    let drafts = L::note_drafts(news.db, news.principal)?;
    let books: Vec<String> = drafts.iter().map(|d| d.book_id.clone()).collect();
    let visible = (news.visible)(&books)?;
    let mut called = Called::in_language(news.db, news.language);
    for d in drafts {
        if !visible.contains(&d.book_id) {
            continue;
        }
        let told = Told::Draft {
            chapter: called.at(&d.edition, &d.href, d.start)?,
            from: d.from_device,
            title: L::book_title(news.db, &d.book_id)?,
            written: (!utf16::is_blank(&d.body)).then(|| utf16::take(&d.body, 160).into_owned()),
        };
        news.add(format!("draft-{}", d.id), "draft", &told, Some(d.book_id), d.created_at);
    }
    Ok(())
}

fn edition(db: &Connection, principal: &str, book: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT e.id FROM reading_edition e
             LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
             WHERE e.series_id = ? ORDER BY (e.text_version = 'wp-pdf-text-1'), (c.revision IS NOT NULL) DESC, e.rowid DESC LIMIT 1",
            [principal, book],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn chapters(db: &Connection, principal: &str, book: &str) -> Result<Option<(i32, i32)>> {
    let Some(edition) = edition(db, principal, book)? else {
        return Ok(None);
    };
    let reach = reach(db, principal, &edition)?;
    if reach.done() {
        return Ok(Some((i32::MAX, i32::MAX)));
    }
    let sections: Vec<(String, usize)> = db
        .prepare_cached("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([&edition], |r| {
            let text: Option<String> = r.get(1)?;
            Ok((r.get(0)?, text.map_or(0, |t| utf16::utf16_len(&t))))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let chapter = |href: &str, offset: i32| {
        let printed = crate::printed::reached(db, &edition, (href, offset))?;
        Ok::<_, Error>(printed.or_else(|| up_to(&sections, href)).unwrap_or(0))
    };
    let read = reach
        .place()
        .map_or(Ok(0), |place| chapter(&place.href, reach.offset))?;
    let saved: Option<(String, i32)> = db
        .query_row_cached(
            "SELECT href, utf16_offset FROM reading_checkpoint WHERE principal_id=? AND edition_id=?",
            [principal, &edition],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let place = saved.map_or(Ok(read), |(href, offset)| chapter(&href, offset))?;
    Ok(Some((read, read.max(place))))
}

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

fn reach(db: &Connection, principal: &str, edition: &str) -> Result<ConfirmedReach> {
    let sections = db
        .prepare_cached(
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
        .prepare_cached(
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
        db.query_row_cached(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .map(Option::unwrap_or_default)
        .ok_or(Error::Failure("invalid_anchor"))
    })
}

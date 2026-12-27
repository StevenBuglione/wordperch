use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::edition_map::{Texts, place_before};
use wordperch_core::thrown::Start;
use wordperch_core::utf16;
use wordperch_intelligence_api::spaces::{Fence, Mark, Subject};
use wordperch_intelligence_api::tasks::store::now_ms;
use wordperch_library_api::notes::Notes as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;
use wordperch_store::{CachedReads as _, Error, Result};

use crate::assistant::decode_some;
use crate::tasks::model::Context;

const PAGE: i32 = 2_000;
const ANSWERING_MS: i64 = 15 * 60 * 1_000;

type Spot = (i32, i32);

struct Pages<'a> {
    db: &'a Connection,
    edition: &'a str,
    hrefs: Vec<String>,
}

fn whole(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

impl<'a> Pages<'a> {
    fn open<C: crate::Config>(db: &'a Connection, edition: &'a str) -> Result<Self> {
        Ok(Self {
            db,
            edition,
            hrefs: C::Position::section_hrefs(db, edition)?,
        })
    }

    fn end(&self) -> Spot {
        (whole(self.hrefs.len()), 0)
    }

    fn index(&self, href: &str) -> Option<i32> {
        self.hrefs.iter().position(|h| h == href).map(whole)
    }

    fn href(&self, section: i32) -> Option<&str> {
        self.hrefs.get(usize::try_from(section).ok()?).map(String::as_str)
    }

    fn length<C: crate::Config>(&self, section: i32) -> Result<i32> {
        let Some(href) = self.href(section) else {
            return Ok(0);
        };
        Ok(C::Notes::section_length(self.db, self.edition, href)?.map_or(0, whole))
    }

    fn settled<C: crate::Config>(&self, (section, offset): Spot) -> Result<Spot> {
        if section >= self.end().0 {
            return Ok(self.end());
        }
        let (mut section, mut offset) = (section, offset);
        while offset == 0 && section > 0 {
            section -= 1;
            offset = self.length::<C>(section)?;
        }
        Ok((section, offset))
    }

    fn onward<C: crate::Config>(&self, (mut section, offset): Spot, by: i32) -> Result<Spot> {
        let mut offset = offset.saturating_add(by);
        while section < self.end().0 {
            let length = self.length::<C>(section)?;
            if offset < length {
                return Ok((section, offset));
            }
            offset -= length;
            section += 1;
        }
        Ok(self.end())
    }

    fn reached<C: crate::Config>(&self, reader: &str) -> Result<Option<Spot>> {
        let reach = C::Evidence::confirmed_reach(self.db, reader, self.edition)?;
        if reach.done() && !self.hrefs.is_empty() {
            return Ok(Some(self.end()));
        }
        Ok(reach.place().and_then(|p| Some((self.index(&p.href)?, p.offset))))
    }

    fn opened<C: crate::Config>(&self, reader: &str) -> Result<Option<Spot>> {
        let saved = C::Position::checkpoint(self.db, reader, self.edition)?;
        Ok(saved.map(|c| (self.index(&c.href).unwrap_or(0), c.offset)))
    }

    fn current<C: crate::Config>(&self, reader: &str) -> Result<Spot> {
        let reached = self.reached::<C>(reader)?.unwrap_or_default();
        Ok(match self.opened::<C>(reader)? {
            None => reached,
            Some(opened) => opened.max(reached.min(self.onward::<C>(opened, PAGE)?)),
        })
    }

    fn furthest<C: crate::Config>(&self, reader: &str) -> Result<Spot> {
        let furthest = self.reached::<C>(reader)?.max(self.opened::<C>(reader)?);
        self.settled::<C>(furthest.unwrap_or_default())
    }

    fn quote<C: crate::Config>(&self, quote: &str) -> Result<Option<Spot>> {
        let quote = utf16::trim(quote);
        let mut last = None;
        for (section, href) in self.hrefs.iter().enumerate() {
            let text = C::Evidence::evidence_text(self.db, self.edition, href)?;
            if let Some(at) = text.rfind(quote) {
                let end = text.get(..at).map_or(0, utf16::utf16_len) + utf16::utf16_len(quote);
                last = Some((whole(section), whole(end)));
            }
        }
        Ok(last)
    }
}

pub fn fence<C: crate::Config>(db: &Connection, reader: &str, book: &str) -> Result<Option<Fence>> {
    let Some(edition) = C::Notes::edition_for(db, reader, book)? else {
        return Ok(None);
    };
    let pages = Pages::open::<C>(db, &edition)?;
    let (section, offset) = pages.current::<C>(reader)?;
    Ok(Some(Fence {
        book: book.to_owned(),
        edition,
        section,
        offset,
    }))
}

struct Waiting {
    subject: Subject,
    id: String,
    thread: String,
    seq: i64,
    context: Vec<Context>,
    from: Option<(String, Option<i32>, i32)>,
    typed_now: bool,
}

fn others(db: &Connection, reader: &str) -> Result<HashSet<(String, String)>> {
    Ok(db
        .prepare_cached("SELECT thread_id, book_id FROM ai_chat_book WHERE principal_id=?")?
        .query_map([reader], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn waiting(db: &Connection, reader: &str, book: &str, edition: &str, renamed: Option<&str>) -> Result<Vec<Waiting>> {
    let mut found = Vec::new();
    let mut statement = db.prepare_cached(
        "SELECT 'message', m.id, m.thread_id, m.seq, m.context, o.edition_id, o.section, o.utf16_offset,
            m.role='reader' AND m.created_at>?4 AND NOT EXISTS (
                SELECT 1 FROM ai_message n WHERE n.thread_id=t.id AND n.seq>m.seq)
         FROM ai_thread t JOIN ai_message m ON m.thread_id=t.id
         LEFT JOIN ai_place o ON o.subject='message' AND o.subject_id=m.id AND o.own=1 AND o.book_id=?2
         WHERE t.principal_id=?1 AND (t.book_id=?2 OR o.edition_id IS NOT NULL OR EXISTS (SELECT 1 FROM ai_chat_book x
            WHERE x.thread_id=t.id AND x.book_id=?2 AND x.since<=m.created_at)) AND NOT EXISTS (SELECT 1 FROM ai_place p
            WHERE p.subject='message' AND p.subject_id=m.id AND p.edition_id=?3)
         UNION ALL
         SELECT 'title', t.id, t.id, 0, NULL, o.edition_id, o.section, o.utf16_offset,
            t.id=?5 OR NOT EXISTS (SELECT 1 FROM ai_message m WHERE m.thread_id=t.id AND (m.role<>'reader'
                OR m.created_at<=?4 OR EXISTS (SELECT 1 FROM ai_message n WHERE n.thread_id=t.id AND n.seq<m.seq)))
         FROM ai_thread t
         LEFT JOIN ai_place o ON o.subject='title' AND o.subject_id=t.id AND o.own=1 AND o.book_id=?2
         WHERE t.principal_id=?1 AND (t.book_id=?2 OR o.edition_id IS NOT NULL OR EXISTS (SELECT 1 FROM ai_chat_book x
            WHERE x.thread_id=t.id AND x.book_id=?2 AND (x.since<=t.created_at OR t.id=?5))) AND EXISTS (SELECT 1 FROM ai_message m WHERE m.thread_id=t.id)
            AND NOT EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='title' AND p.subject_id=t.id AND p.edition_id=?3)
         UNION ALL
         SELECT 'item', k.id, '', 0, NULL, o.edition_id, o.section, o.utf16_offset, 0 FROM ai_memory k
         LEFT JOIN ai_place o ON o.subject='item' AND o.subject_id=k.id AND o.own=1 AND o.book_id=?2
         WHERE k.principal_id=?1 AND (k.space='book' AND k.space_id=?2 OR o.edition_id IS NOT NULL) AND NOT EXISTS (SELECT 1 FROM ai_place p
            WHERE p.subject='item' AND p.subject_id=k.id AND p.edition_id=?3)
         ORDER BY 3, 4",
    )?;
    let mut rows = statement.query(params![reader, book, edition, now_ms() - ANSWERING_MS, renamed])?;
    while let Some(r) = rows.next()? {
        let subject = match r.get::<_, String>(0)?.as_str() {
            "message" => Subject::Message,
            "title" => Subject::Title,
            _ => Subject::Item,
        };
        let from: Option<String> = r.get(5)?;
        let place = (r.get(6)?, r.get::<_, Option<i32>>(7)?.unwrap_or(0));
        found.push(Waiting {
            subject,
            id: r.get(1)?,
            thread: r.get(2)?,
            seq: r.get(3)?,
            context: decode_some(r.get::<_, Option<String>>(4)?.as_deref(), Start::Array)?.unwrap_or_default(),
            from: from.map(|edition| (edition, place.0, place.1)),
            typed_now: r.get::<_, Option<bool>>(8)?.unwrap_or(false),
        });
    }
    Ok(found)
}

struct Moving<'a> {
    pages: &'a Pages<'a>,
    texts: Option<Texts>,
    found: HashMap<(String, i32, i32), Option<Spot>>,
}

impl Moving<'_> {
    fn moved<C: crate::Config>(&mut self, edition: &str, section: i32, offset: i32) -> Result<Option<Spot>> {
        let key = (edition.to_owned(), section, offset);
        if let Some(found) = self.found.get(&key) {
            return Ok(*found);
        }
        let found = self.find::<C>(edition, section, offset)?;
        self.found.insert(key, found);
        Ok(found)
    }

    fn find<C: crate::Config>(&mut self, edition: &str, section: i32, offset: i32) -> Result<Option<Spot>> {
        if (section, offset) == (0, 0) {
            return Ok(Some((0, 0)));
        }
        let db = self.pages.db;
        let before = Pages::open::<C>(db, edition)?;
        if (section, offset) == before.end() {
            return Ok(Some(self.pages.end()));
        }
        let Some(href) = before.href(section) else {
            return Ok(None);
        };
        let old = C::Evidence::evidence_text(db, edition, href)?;
        if self.texts.is_none() {
            let mut sections = Vec::new();
            for href in &self.pages.hrefs {
                sections.push((href.clone(), C::Evidence::evidence_text(db, self.pages.edition, href)?));
            }
            self.texts = Some(Texts::new(sections));
        }
        let found = self
            .texts
            .as_ref()
            .and_then(|texts| place_before(&old, texts, href, offset));
        Ok(found.and_then(|(href, at)| Some((self.pages.index(&href)?, at))))
    }
}

pub fn carried<C: crate::Config>(db: &Connection, from: &Fence, edition: &str) -> Result<Option<Spot>> {
    let pages = Pages::open::<C>(db, edition)?;
    let mut moving = Moving {
        pages: &pages,
        texts: None,
        found: HashMap::new(),
    };
    moving.moved::<C>(&from.edition, from.section, from.offset)
}

fn earlier(db: &Connection, thread: &str, edition: &str, seq: i64) -> Result<Option<Spot>> {
    let mut statement = db.prepare_cached(
        "SELECT p.section, p.utf16_offset FROM ai_message m JOIN ai_place p
            ON p.subject='message' AND p.subject_id=m.id AND p.edition_id=?2 WHERE m.thread_id=?1 AND m.seq<?3",
    )?;
    let mut rows = statement.query(params![thread, edition, seq])?;
    let mut furthest = (0, 0);
    while let Some(r) = rows.next()? {
        let Some(section) = r.get::<_, Option<i32>>(0)? else {
            return Ok(None);
        };
        furthest = furthest.max((section, r.get(1)?));
    }
    Ok(Some(furthest))
}

pub fn unplaced<C: crate::Config>(
    db: &Connection,
    reader: &str,
    book: &str,
    renamed: Option<&str>,
) -> Result<Vec<Mark>> {
    let Some(edition) = C::Notes::edition_for(db, reader, book)? else {
        return Ok(Vec::new());
    };
    let waiting = waiting(db, reader, book, &edition, renamed)?;
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let others = others(db, reader)?;
    let pages = Pages::open::<C>(db, &edition)?;
    let now = pages.furthest::<C>(reader)?;
    let current = pages.settled::<C>(pages.current::<C>(reader)?)?;
    let one_text = C::Position::read_editions(db, reader, book)?
        .iter()
        .all(|used| *used == edition);
    let mut moving = Moving {
        pages: &pages,
        texts: None,
        found: HashMap::new(),
    };
    let mut marks: Vec<Mark> = Vec::new();
    let mut running: HashMap<&str, Option<Spot>> = HashMap::new();
    for item in &waiting {
        let own = item.from.is_none();
        let place = if let Some((from, section, offset)) = &item.from {
            match section {
                Some(section) => moving.moved::<C>(from, *section, *offset)?,
                None => None,
            }
        } else {
            let base = match (item.typed_now, one_text) {
                (true, _) => current,
                (false, true) => now,
                (false, false) => pages.end(),
            };
            quoted::<C>(&pages, reader, (book, &others), item, base)?
        };
        let place = if item.subject == Subject::Message {
            let marked = running.get(item.thread.as_str()).copied().unwrap_or(Some((0, 0)));
            let before = marked
                .zip(earlier(db, &item.thread, &edition, item.seq)?)
                .map(|(marked, before)| marked.max(before));
            let place = if own {
                place.zip(before).map(|(place, before)| place.max(before))
            } else {
                place
            };
            running.insert(&item.thread, place.zip(before).map(|(place, before)| place.max(before)));
            place
        } else {
            place
        };
        marks.push(Mark {
            subject: item.subject,
            id: item.id.clone(),
            book: book.to_owned(),
            edition: edition.clone(),
            place,
            own,
        });
    }
    Ok(marks)
}

fn quoted<C: crate::Config>(
    pages: &Pages<'_>,
    reader: &str,
    (book, others): (&str, &HashSet<(String, String)>),
    item: &Waiting,
    base: Spot,
) -> Result<Option<Spot>> {
    let mut place = base;
    for context in &item.context {
        if let Some(other) = context.book.as_ref().filter(|other| *other != book) {
            if others.contains(&(item.thread.clone(), other.clone())) {
                continue;
            }
            return Ok(None);
        }
        let Some(quote) = context.quote.as_deref().filter(|q| !utf16::is_blank(q)) else {
            continue;
        };
        let at = match pages.quote::<C>(quote)? {
            Some(at) => at,
            None => pages.onward::<C>(pages.opened::<C>(reader)?.unwrap_or_default(), PAGE)?,
        };
        place = place.max(at);
    }
    Ok(Some(place))
}

pub fn put_places(db: &Connection, marks: &[Mark]) -> Result<()> {
    let mut statement = db.prepare_cached(
        "INSERT OR IGNORE INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own,book_id)
            VALUES(?,?,?,?,?,?,?)",
    )?;
    for mark in marks {
        statement.execute(params![
            mark.subject.as_str(),
            mark.id,
            mark.edition,
            mark.place.map(|(section, _)| section),
            mark.place.map_or(0, |(_, offset)| offset),
            i64::from(mark.own),
            mark.book,
        ])?;
    }
    Ok(())
}

pub fn place_new<C: crate::Config>(store: &wordperch_store::Store, reader: &str, books: &[String]) -> Result<()> {
    let marks = store.read(|db| {
        let found = books.iter().map(|book| unplaced::<C>(db, reader, book, None));
        found.collect::<Result<Vec<_>>>()
    })?;
    let marks = marks.concat();
    if marks.is_empty() {
        return Ok(());
    }
    store.write(|tx| put_places(tx, &marks))
}

pub(super) fn here<C: crate::Config>(db: &Connection, reader: &str, book: &str) -> Result<(String, Spot)> {
    let edition = C::Notes::edition_for(db, reader, book)?.ok_or(Error::Failure("passage_not_read"))?;
    let spot = Pages::open::<C>(db, &edition)?.furthest::<C>(reader)?;
    Ok((edition, spot))
}

pub fn furthest<C: crate::Config>(db: &Connection, reader: &str, books: &[String]) -> Result<Vec<Mark>> {
    let mut marks = Vec::with_capacity(books.len());
    for book in books {
        if C::Notes::edition_for(db, reader, book)?.is_none() {
            continue;
        }
        let (edition, place) = here::<C>(db, reader, book)?;
        marks.push(Mark {
            subject: Subject::Message,
            id: String::new(),
            book: book.clone(),
            edition,
            place: Some(place),
            own: false,
        });
    }
    Ok(marks)
}

pub fn raise(db: &Connection, message: &str, marks: &[Mark]) -> Result<()> {
    let mut statement = db.prepare_cached(
        "INSERT INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own,book_id)
            VALUES('message',?1,?2,?3,?4,0,?5)
            ON CONFLICT DO UPDATE SET section=excluded.section, utf16_offset=excluded.utf16_offset
            WHERE ai_place.section IS NOT NULL AND (ai_place.section,ai_place.utf16_offset)<(?3,?4)",
    )?;
    for mark in marks {
        if let Some((section, offset)) = mark.place {
            statement.execute(params![message, mark.edition, section, offset, mark.book])?;
        }
    }
    Ok(())
}

pub(super) fn place_of(db: &Connection, subject: Subject, id: &str, edition: &str) -> Result<Option<Spot>> {
    Ok(db
        .query_row_cached(
            "SELECT section, utf16_offset FROM ai_place WHERE subject=? AND subject_id=? AND edition_id=?
                AND section IS NOT NULL",
            [subject.as_str(), id, edition],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn copy_places(db: &Connection, from: &str, to: &str) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own,book_id)
            SELECT subject,?2,edition_id,section,utf16_offset,own,book_id FROM ai_place WHERE subject='message' AND subject_id=?1",
        [from, to],
    )?;
    super::memory::follow(db, from, to, now_ms())
}

pub fn retitled(db: &Connection, thread: &str) -> Result<()> {
    db.execute("DELETE FROM ai_place WHERE subject='title' AND subject_id=?", [thread])?;
    Ok(())
}

pub fn places<C: crate::Config>(db: &Connection, fence: &Fence, spots: &[(String, i32)]) -> Result<Vec<bool>> {
    let pages = Pages::open::<C>(db, &fence.edition)?;
    let reached = |(href, offset): &(String, i32)| {
        pages
            .index(href)
            .is_some_and(|section| (section, *offset) <= (fence.section, fence.offset))
    };
    Ok(spots.iter().map(reached).collect())
}

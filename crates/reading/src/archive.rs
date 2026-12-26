mod pretty;

pub use pretty::pretty;

use std::collections::HashMap;
use std::fmt::Write as _;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_core::java;
use wordperch_core::numeric::Wrap as _;
use wordperch_library_api::shelves::Rules;
pub use wordperch_reading_api::archive::FORMAT;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Archive {
    pub format: &'static str,
    pub version: i32,
    pub exported_at: i64,
    pub notes: Vec<Note>,
    pub bookmarks: Vec<Bookmark>,
    pub places: Vec<Place>,
    pub marks: Vec<Mark>,
    pub ratings: Vec<Rating>,
    pub chapters: Vec<Chapter>,
    pub reading_time: Vec<ReadingTime>,
    pub finishes: Vec<Finish>,
    pub goals: Option<Goals>,
    pub shelves: Vec<Shelf>,
    pub music: Vec<crate::music::Music>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recordings: Vec<wordperch_reading_api::recorded::Recording>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notebook: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub book_id: String,
    pub title: String,
    pub edition_sha256: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub anchor: Anchor,
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub anchor: Anchor,
    pub excerpt: String,
    pub chapter: Option<i32>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Place {
    pub anchor: Anchor,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub book_id: String,
    pub title: String,
    pub mark: String,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub book_id: String,
    pub title: String,
    pub rating: String,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub book_id: String,
    pub title: String,
    #[serde(skip)]
    pub edition: String,
    pub edition_sha256: String,
    pub href: String,
    pub completed_at: i64,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingTime {
    pub book_id: String,
    pub title: String,
    pub hour: i64,
    pub millis: i64,
    pub words: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finish {
    pub book_id: String,
    pub title: String,
    pub at: i64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goals {
    pub books_per_year: Option<i32>,
    pub minutes_per_day: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Shelf {
    pub kind: String,
    pub name: String,
    pub description: Option<String>,
    pub rules: Option<Rules>,
    pub sort: String,
    pub shared: bool,
    pub home: bool,
    pub books: Vec<String>,
}

impl Archive {
    #[must_use]
    pub fn only(mut self, book: &str) -> Self {
        self.notes.retain(|n| n.anchor.book_id == book);
        self.bookmarks.retain(|b| b.anchor.book_id == book);
        self.places.retain(|p| p.anchor.book_id == book);
        self.marks.retain(|m| m.book_id == book);
        self.ratings.retain(|r| r.book_id == book);
        self.chapters.retain(|c| c.book_id == book);
        self.reading_time.retain(|t| t.book_id == book);
        self.finishes.retain(|f| f.book_id == book);
        self.music.retain(|m| m.book_id == book);
        self.recordings.retain(|r| r.book_id == book);
        self.goals = None;
        self
    }
}

pub(crate) fn int(value: i64) -> i32 {
    value.wrap()
}

pub(crate) struct Names<'a> {
    db: &'a Connection,
    titles: HashMap<String, String>,
    hashes: HashMap<String, String>,
}

impl<'a> Names<'a> {
    pub(crate) fn new(db: &'a Connection) -> Self {
        Self {
            db,
            titles: HashMap::new(),
            hashes: HashMap::new(),
        }
    }

    pub(crate) fn title<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
        &mut self,
        book: &str,
    ) -> rusqlite::Result<String> {
        if let Some(title) = self.titles.get(book) {
            return Ok(title.clone());
        }
        let title = L::book_title(self.db, book)?;
        self.titles.insert(book.to_owned(), title.clone());
        Ok(title)
    }

    pub(crate) fn sha(&mut self, edition: &str) -> rusqlite::Result<String> {
        if let Some(sha) = self.hashes.get(edition) {
            return Ok(sha.clone());
        }
        let sha = self
            .db
            .query_row_cached("SELECT source_sha256 FROM reading_edition WHERE id=?", [edition], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten()
            .unwrap_or_default();
        self.hashes.insert(edition.to_owned(), sha.clone());
        Ok(sha)
    }

    fn anchor<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
        &mut self,
        book: String,
        edition: &str,
        href: String,
        start: i32,
        end: i32,
    ) -> rusqlite::Result<Anchor> {
        Ok(Anchor {
            title: self.title::<L>(&book)?,
            edition_sha256: self.sha(edition)?,
            book_id: book,
            href,
            start,
            end,
        })
    }
}

pub fn note_tags(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(&here) = chars.get(i) {
        let before = i.checked_sub(1).and_then(|p| chars.get(p)).copied();
        let starts = here == '#'
            && before.is_none_or(|c| !(crate::text::letter(c) || crate::text::number(c) || c == '_' || c == '&'))
            && chars
                .get(i + 1)
                .is_some_and(|&c| crate::text::letter(c) || crate::text::number(c));
        if !starts {
            i += 1;
            continue;
        }
        let end = chars.len().min(i + 41);
        let length = chars.get(i + 2..end).map_or(0, |rest| {
            rest.iter()
                .take_while(|&&c| crate::text::letter(c) || crate::text::number(c) || c == '_' || c == '-')
                .count()
        });
        let j = i + 2 + length;
        let tag = chars
            .get(i + 1..j)
            .unwrap_or_default()
            .iter()
            .collect::<String>()
            .to_lowercase();
        if !found.contains(&tag) {
            found.push(tag);
        }
        i = j;
    }
    found
}

pub fn archive<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    now: i64,
) -> rusqlite::Result<Archive> {
    let mut names = Names::new(db);
    let notes = notes::<L>(db, &mut names, principal)?;
    let bookmarks = bookmarks::<L>(db, &mut names, principal)?;
    let places = places::<L>(db, &mut names, principal)?;
    let (marks, ratings) = marks::<L>(db, &mut names, principal)?;
    let chapters = chapters::<L>(db, &mut names, principal)?;
    let (reading_time, finishes) = time::<L>(db, &mut names, principal)?;
    let stored = crate::stats::goals(db, principal)?;
    let goals = (stored.revision > 0 && (stored.books_per_year.is_some() || stored.minutes_per_day.is_some()))
        .then_some(Goals {
            books_per_year: stored.books_per_year,
            minutes_per_day: stored.minutes_per_day,
        });
    let mut kept = Vec::new();
    for shelf in L::shelves(db, principal, "", None)?.mine {
        let books = if shelf.smart() {
            Vec::new()
        } else {
            L::shelf_books(db, &shelf.id)?
        };
        kept.push(Shelf {
            kind: shelf.kind,
            name: shelf.name,
            description: shelf.description,
            rules: shelf.rules,
            sort: shelf.sort,
            shared: shelf.shared,
            home: shelf.home,
            books,
        });
    }
    let music = crate::music::exported::<L>(db, &mut names, principal)?;
    Ok(Archive {
        format: FORMAT,
        version: 1,
        exported_at: now,
        notes,
        bookmarks,
        places,
        marks,
        ratings,
        chapters,
        reading_time,
        finishes,
        goals,
        shelves: kept,
        music,
        recordings: Vec::new(),
        notebook: None,
    })
}

fn notes<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<Vec<Note>> {
    let mut statement = db.prepare_cached("SELECT id, book_id, edition_id, href, start_offset, end_offset, quote, body, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note.edition_id AND c.href=reader_note.href
                AND c.utf16_offset<=reader_note.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), created_at, updated_at, author FROM reader_note WHERE principal_id=? ORDER BY book_id, href, start_offset")?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let edition: String = r.get(2)?;
        let anchor = names.anchor::<L>(r.get(1)?, &edition, r.get(3)?, int(r.get(4)?), int(r.get(5)?))?;
        let body: String = r.get(7)?;
        out.push(Note {
            id: r.get(0)?,
            anchor,
            quote: r.get(6)?,
            tags: note_tags(&body),
            body,
            chapter: r.get::<_, Option<i64>>(8)?.map(int),
            created_at: r.get(9)?,
            updated_at: r.get(10)?,
            author: r.get(11)?,
        });
    }
    Ok(out)
}

fn bookmarks<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<Vec<Bookmark>> {
    let mut statement = db.prepare_cached("SELECT book_id, edition_id, href, utf16_offset, excerpt, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_bookmark.edition_id AND c.href=reader_bookmark.href
                AND c.utf16_offset<=reader_bookmark.utf16_offset ORDER BY c.utf16_offset DESC LIMIT 1), created_at FROM reader_bookmark WHERE principal_id=? ORDER BY book_id, href, utf16_offset")?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let edition: String = r.get(1)?;
        out.push(Bookmark {
            anchor: names.anchor::<L>(r.get(0)?, &edition, r.get(2)?, int(r.get(3)?), int(r.get(3)?))?,
            excerpt: r.get(4)?,
            chapter: r.get::<_, Option<i64>>(5)?.map(int),
            created_at: r.get(6)?,
        });
    }
    Ok(out)
}

fn places<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<Vec<Place>> {
    let mut statement = db.prepare_cached(
        "SELECT e.series_id, c.edition_id, c.href, c.utf16_offset FROM reading_checkpoint c
         JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?",
    )?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let edition: String = r.get(1)?;
        let offset = int(r.get(3)?);
        out.push(Place {
            anchor: names.anchor::<L>(r.get(0)?, &edition, r.get(2)?, offset, offset)?,
        });
    }
    Ok(out)
}

fn marks<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<(Vec<Mark>, Vec<Rating>)> {
    let mut statement =
        db.prepare_cached("SELECT book_id, mark, at FROM reader_book_mark WHERE principal_id=? ORDER BY at")?;
    let mut rows = statement.query([principal])?;
    let mut marks = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        marks.push(Mark {
            title: names.title::<L>(&book)?,
            book_id: book,
            mark: r.get(1)?,
            at: r.get(2)?,
        });
    }
    let mut statement =
        db.prepare_cached("SELECT book_id, rating, at FROM reader_book_rating WHERE principal_id=? ORDER BY at")?;
    let mut rows = statement.query([principal])?;
    let mut ratings = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        ratings.push(Rating {
            title: names.title::<L>(&book)?,
            book_id: book,
            rating: r.get(1)?,
            at: r.get(2)?,
        });
    }
    Ok((marks, ratings))
}

fn chapters<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<Vec<Chapter>> {
    let mut statement = db.prepare_cached(
        "SELECT e.series_id, c.edition_id, c.href, c.completed_at, c.mode FROM reader_chapter_completion c
         JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=? ORDER BY e.series_id, c.completed_at, c.href",
    )?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        let edition: String = r.get(1)?;
        out.push(Chapter {
            title: names.title::<L>(&book)?,
            edition_sha256: names.sha(&edition)?,
            edition,
            book_id: book,
            href: r.get(2)?,
            completed_at: r.get(3)?,
            mode: r.get(4)?,
        });
    }
    Ok(out)
}

fn time<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    names: &mut Names<'_>,
    principal: &str,
) -> rusqlite::Result<(Vec<ReadingTime>, Vec<Finish>)> {
    let mut statement = db.prepare_cached(
        "SELECT book_id, hour, millis, words FROM reader_reading_time WHERE principal_id=? ORDER BY book_id, hour",
    )?;
    let mut rows = statement.query([principal])?;
    let mut reading = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        reading.push(ReadingTime {
            title: names.title::<L>(&book)?,
            book_id: book,
            hour: r.get(1)?,
            millis: r.get(2)?,
            words: r.get(3)?,
        });
    }
    let mut statement =
        db.prepare_cached("SELECT book_id, at, source FROM reader_finish_event WHERE principal_id=? ORDER BY at")?;
    let mut rows = statement.query([principal])?;
    let mut finishes = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        finishes.push(Finish {
            title: names.title::<L>(&book)?,
            book_id: book,
            at: r.get(1)?,
            source: r.get(2)?,
        });
    }
    Ok((reading, finishes))
}

pub(crate) fn cell(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

struct Shelved {
    shelf: &'static str,
    rating: i32,
    read: Option<i64>,
    added: Option<i64>,
}

#[derive(Default)]
struct Listed {
    rows: Vec<(String, Shelved)>,
    index: HashMap<String, usize>,
}

impl Listed {
    fn get_or_put(&mut self, book: String, kind: &'static str) -> Option<&mut Shelved> {
        let count = self.rows.len();
        let index = *self.index.entry(book.clone()).or_insert(count);
        if index == count {
            self.rows.push((
                book,
                Shelved {
                    shelf: kind,
                    rating: 0,
                    read: None,
                    added: None,
                },
            ));
        }
        self.rows.get_mut(index).map(|(_, row)| row)
    }
}

pub fn goodreads(db: &Connection, principal: &str) -> rusqlite::Result<String> {
    let mut rows = Listed::default();
    let mut statement = db.prepare_cached(
        "SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
         WHERE c.principal_id=?",
    )?;
    for book in statement.query_map([principal], |r| r.get::<_, String>(0))? {
        rows.get_or_put(book?, "currently-reading");
    }
    let mut statement = db.prepare_cached(
        "SELECT book_id, mark, at FROM reader_book_mark WHERE principal_id=? AND mark IN ('finished','next')",
    )?;
    let mut marked = statement.query([principal])?;
    while let Some(r) = marked.next()? {
        let Some(row) = rows.get_or_put(r.get(0)?, "to-read") else {
            continue;
        };
        let time: i64 = r.get(2)?;
        if r.get::<_, String>(1)? == "finished" {
            row.shelf = "read";
            row.read = Some(time);
        } else if row.shelf == "to-read" {
            row.added = Some(time);
        }
    }
    let mut statement = db.prepare_cached("SELECT book_id, rating FROM reader_book_rating WHERE principal_id=?")?;
    let mut rated = statement.query([principal])?;
    while let Some(r) = rated.next()? {
        let book: String = r.get(0)?;
        if let Some((_, row)) = rows.index.get(&book).and_then(|&at| rows.rows.get_mut(at)) {
            row.rating = match r.get::<_, String>(1)?.as_str() {
                "loved" => 5,
                "liked" => 4,
                _ => 2,
            };
        }
    }
    goodreads_rows(db, &rows.rows)
}

fn goodreads_rows(db: &Connection, rows: &[(String, Shelved)]) -> rusqlite::Result<String> {
    let day = |t: Option<i64>| {
        t.map_or_else(String::new, |t| {
            java::local_date(t.div_euclid(86_400)).replace('-', "/")
        })
    };
    let mut out = String::from("Title,Author,ISBN,My Rating,Date Read,Date Added,Exclusive Shelf\n");
    let mut statement = db.prepare_cached(
        "SELECT b.title, COALESCE(b.isbn,''), COALESCE((SELECT w.name FROM catalog_writer w WHERE w.connection_id=b.connection_id
           AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter ORDER BY w.position LIMIT 1), '')
         FROM catalog_book b WHERE b.book_id=?
         ORDER BY EXISTS(SELECT 1 FROM private_copy own WHERE own.id=b.copy_id)",
    )?;
    for (book, row) in rows {
        let found = statement
            .query_row(params![book], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })
            .optional()?;
        let Some((title, isbn, author)) = found else { continue };
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{}",
            cell(&title),
            cell(&author),
            cell(&isbn),
            row.rating,
            day(row.read),
            day(row.added.or(row.read)),
            row.shelf
        );
    }
    Ok(out)
}

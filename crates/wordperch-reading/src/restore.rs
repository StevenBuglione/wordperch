//! Putting back a reader's archive (Kotlin `ReaderArchiveStore.parse`, `place` and `restore`): the export's
//! `wordperch.json`, read as kotlinx reads it with `ignoreUnknownKeys`, and what it holds written back for the books
//! the reader can open here. Nothing already on the server changes.
//!
//! [`parse`] says [`Parsed::Kotlin`] for text Rust's JSON reader refuses: kotlinx reads some of it its own way
//! (quoted numbers, lone surrogates, repeated keys), so the caller leaves those to Kotlin.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_domain::reading::checkpoint::CheckpointRequest;
use wordperch_library::{notes, shelves};

use crate::archive::FORMAT;
use crate::{position, stats};

/// The most notes, bookmarks, places, marks, ratings and chapters an archive may hold (`MAX_ITEMS`).
const MAX_ITEMS: usize = 50_000;

fn format() -> String {
    FORMAT.to_owned()
}

const fn first_version() -> i32 {
    1
}

/// `ReaderArchive` as an import reads it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    #[serde(default = "format")]
    pub format: String,
    #[serde(default = "first_version")]
    pub version: i32,
    #[serde(default)]
    pub exported_at: i64,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub places: Vec<Place>,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub ratings: Vec<Rating>,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub reading_time: Vec<ReadingTime>,
    #[serde(default)]
    pub finishes: Vec<Finish>,
    #[serde(default)]
    pub goals: Option<Goals>,
    #[serde(default)]
    pub shelves: Vec<Shelf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub book_id: String,
    pub title: String,
    pub edition_sha256: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub anchor: Anchor,
    pub quote: String,
    pub body: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub anchor: Anchor,
    pub excerpt: String,
    #[serde(default)]
    pub chapter: Option<i32>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub anchor: Anchor,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub book_id: String,
    pub title: String,
    pub mark: String,
    pub at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub book_id: String,
    pub title: String,
    pub rating: String,
    pub at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub book_id: String,
    pub title: String,
    pub edition_sha256: String,
    pub href: String,
    pub completed_at: i64,
    pub mode: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingTime {
    pub book_id: String,
    pub title: String,
    pub hour: i64,
    pub millis: i64,
    pub words: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finish {
    pub book_id: String,
    pub title: String,
    pub at: i64,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goals {
    #[serde(default)]
    pub books_per_year: Option<i32>,
    #[serde(default)]
    pub minutes_per_day: Option<i32>,
}

fn added() -> String {
    "added".to_owned()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Shelf {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Read with unknown keys dropped, as the archive's `Json` reads `ShelfRules` ([`rules`]).
    #[serde(default, deserialize_with = "rules")]
    pub rules: Option<shelves::Rules>,
    #[serde(default = "added")]
    pub sort: String,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub home: bool,
    #[serde(default)]
    pub books: Vec<String>,
}

/// A shelf's rules with `ignoreUnknownKeys`: the keys `ShelfRules` doesn't have are dropped before it is read.
fn rules<'de, D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Option<shelves::Rules>, D::Error> {
    const KNOWN: [&str; 10] = [
        "authors",
        "series",
        "genres",
        "formats",
        "states",
        "ratings",
        "addedWithinDays",
        "minHours",
        "maxHours",
        "libraries",
    ];
    match Option::<serde_json::Value>::deserialize(deserializer)? {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Object(mut fields)) => {
            fields.retain(|k, _| KNOWN.contains(&k.as_str()));
            serde_json::from_value(serde_json::Value::Object(fields))
                .map(Some)
                .map_err(serde::de::Error::custom)
        }
        Some(_) => Err(serde::de::Error::custom("rules must be an object")),
    }
}

/// An upload's archive text (`importArchive`'s first step).
#[derive(Debug)]
pub enum Unpacked {
    Text(String),
    /// A ZIP without a `wordperch.json`: `invalid_archive`.
    Missing,
    /// Bytes Kotlin reads its own way: not UTF-8 (it puts U+FFFD in), or a ZIP `ZipInputStream` reads or refuses
    /// in ways only Kotlin's reader reproduces.
    Kotlin,
}

/// The most an entry may expand to here; Kotlin reads only 32 MiB of the archive's own entry.
const MAX_ENTRY: usize = 32 << 20;
const LOCAL: [u8; 4] = *b"PK\x03\x04";

/// The text of an upload: an export's ZIP holding `wordperch.json` (the first entry of that name in any folder), or
/// `wordperch.json` itself. A ZIP is read from its local headers, as `ZipInputStream` reads it; an entry with a data
/// descriptor, encryption, another compression method, ZIP64 sizes or sizes and checksums that don't add up is left
/// to Kotlin.
pub fn unpack(upload: &[u8]) -> Unpacked {
    if !(upload.len() > 4 && upload.starts_with(b"PK")) {
        return std::str::from_utf8(upload).map_or(Unpacked::Kotlin, |t| Unpacked::Text(t.to_owned()));
    }
    let le16 = |at: usize| usize::from(u16::from_le_bytes([upload[at], upload[at + 1]]));
    let le32 = |at: usize| u32::from_le_bytes([upload[at], upload[at + 1], upload[at + 2], upload[at + 3]]);
    let mut at = 0;
    while upload.len() >= at + 30 && upload[at..at + 4] == LOCAL {
        let (flags, method, crc, packed, size) =
            (le16(at + 6), le16(at + 8), le32(at + 14), le32(at + 18), le32(at + 22));
        let (name_end, data) = (at + 30 + le16(at + 26), at + 30 + le16(at + 26) + le16(at + 28));
        let (Ok(packed), Ok(size)) = (usize::try_from(packed), usize::try_from(size)) else {
            return Unpacked::Kotlin;
        };
        if flags & 0x9 != 0
            || !matches!(method, 0 | 8)
            || packed == 0xFFFF_FFFF
            || size == 0xFFFF_FFFF
            || size > MAX_ENTRY
        {
            return Unpacked::Kotlin;
        }
        let (Some(name), Some(bytes)) = (upload.get(at + 30..name_end), upload.get(data..data + packed)) else {
            return Unpacked::Kotlin;
        };
        let content = if method == 0 {
            (packed == size).then(|| bytes.to_vec())
        } else {
            inflate(bytes, size)
        };
        let (Ok(name), Some(content)) = (std::str::from_utf8(name), content) else {
            return Unpacked::Kotlin;
        };
        if crc32fast::hash(&content) != crc {
            return Unpacked::Kotlin;
        }
        if name.rsplit('/').next() == Some("wordperch.json") {
            return String::from_utf8(content).map_or(Unpacked::Kotlin, Unpacked::Text);
        }
        at = data + packed;
    }
    Unpacked::Missing
}

/// A raw DEFLATE stream that fills exactly `size` bytes and ends exactly where the entry does, as `ZipInputStream`
/// checks; `None` otherwise.
fn inflate(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
    let mut out = vec![0; size];
    let mut state = DecompressorOxide::new();
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let (status, read, written) = decompress(&mut state, packed, &mut out, 0, flags);
    (status == TINFLStatus::Done && read == packed.len() && written == size).then_some(out)
}

/// What [`parse`] made of an archive's text.
#[derive(Debug)]
pub enum Parsed {
    Read(Box<Incoming>),
    /// Text Rust's JSON reader refuses, which Kotlin's may read its own way.
    Kotlin,
}

/// `ReaderArchiveStore.parse`: the archive, once its format, version and size are right; `invalid_archive` if not.
pub fn parse(text: &str) -> Result<Parsed> {
    let Ok(archive) = serde_json::from_str::<Incoming>(text) else {
        return Ok(Parsed::Kotlin);
    };
    let count = archive.notes.len()
        + archive.bookmarks.len()
        + archive.places.len()
        + archive.marks.len()
        + archive.ratings.len()
        + archive.chapters.len();
    if archive.format != FORMAT || archive.version != 1 || count > MAX_ITEMS {
        return Err(Error::Failure("invalid_archive"));
    }
    Ok(Parsed::Read(Box::new(archive)))
}

impl Incoming {
    /// The books with a place in their text (notes, bookmarks, places and chapters), in the archive's order.
    pub fn with_places(&self) -> Vec<String> {
        let ids = self.notes.iter().map(|n| &n.anchor.book_id);
        let ids = ids.chain(self.bookmarks.iter().map(|b| &b.anchor.book_id));
        let ids = ids.chain(self.places.iter().map(|p| &p.anchor.book_id));
        distinct(ids.chain(self.chapters.iter().map(|c| &c.book_id)))
    }

    /// Every book the archive names, those with places first: at most 500, with IDs of 1 to 64 units.
    pub fn books(&self) -> Vec<String> {
        let placed = self.with_places();
        let others = self.marks.iter().map(|m| &m.book_id);
        let others = others.chain(self.ratings.iter().map(|r| &r.book_id));
        let others = others.chain(self.reading_time.iter().map(|t| &t.book_id));
        let all = distinct(
            placed
                .iter()
                .chain(others.chain(self.finishes.iter().map(|f| &f.book_id))),
        );
        all.into_iter()
            .filter(|id| (1..=64).contains(&kotlin::utf16_len(id)))
            .take(500)
            .collect()
    }
}

fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.filter(|id| seen.insert(id.as_str())).cloned().collect()
}

/// `ImportReport`: what an import put back, and what it couldn't.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub notes: i32,
    pub bookmarks: i32,
    pub places: i32,
    pub marks: i32,
    pub ratings: i32,
    pub chapters: i32,
    pub reading_time: i32,
    pub finishes: i32,
    pub goals: i32,
    pub shelves: i32,
    pub already_here: i32,
    pub missing_books: Vec<String>,
    pub unplaced: Vec<String>,
}

/// `textOf`: the edition's text of `href`, if it has that section.
fn text_of(db: &Connection, edition: &str, href: &str) -> Result<Option<Vec<u16>>> {
    Ok(position::section_text(db, edition, href)?.map(|text| text.encode_utf16().collect()))
}

/// `hrefs`: the edition's sections, in the order SQLite gives them without an `ORDER BY`, as Kotlin asks.
fn hrefs(db: &Connection, edition: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT href FROM reading_resource WHERE edition_id=?")?
        .query_map([edition], |r| r.get(0))?
        .collect()
}

/// A place found for an anchor: its section, and the start and end of the range (`start until end`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// The words searched for: trimmed, without a closing `…`, at most 400 units, trimmed again.
fn needle(words: &str) -> Vec<u16> {
    let mut units: Vec<u16> = kotlin::trim(words).encode_utf16().collect();
    if units.last() == Some(&0x2026) {
        units.pop();
    }
    units.truncate(400);
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(kotlin::is_whitespace);
    let start = units.iter().position(|u| !space(u)).unwrap_or(units.len());
    let end = units.iter().rposition(|u| !space(u)).map_or(start, |at| at + 1);
    units[start..end.max(start)].to_vec()
}

fn len_i32(units: &[u16]) -> i32 {
    i32::try_from(units.len()).unwrap_or(i32::MAX)
}

/// `place`: where `anchor` is in `edition`. As it was when the file is the same one; otherwise where `words` are found,
/// first in the same section and then anywhere in the book. `None` when they are gone.
pub fn place(db: &Connection, edition: &str, same_file: bool, anchor: &Anchor, words: &str) -> Result<Option<Spot>> {
    let length = anchor.end.wrapping_sub(anchor.start).max(0);
    let spot = |href: &str, start: i32, end: i32| Spot {
        href: href.to_owned(),
        start,
        end,
    };
    if same_file {
        let Some(text) = text_of(db, edition, &anchor.href)? else {
            return Ok(None);
        };
        let n = len_i32(&text);
        let fits = (0..=n).contains(&anchor.start) && (anchor.start..=n).contains(&anchor.end);
        return Ok(fits.then(|| spot(&anchor.href, anchor.start, anchor.end)));
    }
    let needle = needle(words);
    if needle.len() < 8 {
        let Some(text) = text_of(db, edition, &anchor.href)? else {
            return Ok(None);
        };
        return Ok((anchor.end <= len_i32(&text)).then(|| spot(&anchor.href, anchor.start, anchor.end)));
    }
    let mut order = vec![anchor.href.clone()];
    order.extend(hrefs(db, edition)?.into_iter().filter(|h| *h != anchor.href));
    for href in order {
        let Some(text) = text_of(db, edition, &href)? else {
            continue;
        };
        if let Some(at) = text.windows(needle.len()).position(|w| w == needle.as_slice()) {
            let at = i32::try_from(at).unwrap_or(i32::MAX);
            let width = length.max(len_i32(&needle)).min(len_i32(&text) - at);
            return Ok(Some(spot(&href, at, at + width)));
        }
    }
    Ok(None)
}

/// What [`restore`] puts back for: the books the reader can open here, and for each with a reading copy its edition
/// and that file's hash.
#[derive(Debug)]
pub struct Here<'a> {
    pub visible: &'a HashSet<String>,
    pub editions: &'a HashMap<String, (String, String)>,
}

/// Counts and lists as `restore` keeps them.
#[derive(Default)]
struct Tally {
    report: Report,
    missing: Vec<String>,
}

impl Tally {
    fn missing(&mut self, title: &str) {
        if !self.missing.iter().any(|t| t == title) {
            self.missing.push(title.to_owned());
        }
    }

    fn unplaced(&mut self, quote: &str) {
        self.report.unplaced.push(kotlin::take(quote, 80).into_owned());
    }

    fn counted(&mut self, added: usize, count: fn(&mut Report) -> &mut i32) {
        if added > 0 {
            *count(&mut self.report) += 1;
        } else {
            self.report.already_here += 1;
        }
    }
}

/// `restore`: puts back what `archive` holds for `principal`. Nothing already here changes: a note with the same ID,
/// a bookmark at the same place, a place in a book already started, a mark or rating already set, a chapter already
/// completed. A completed chapter goes back to the same section of the reader's copy; a copy without it skips it.
pub fn restore(db: &Connection, principal: &str, archive: &Incoming, here: &Here<'_>, now: i64) -> Result<Report> {
    let mut tally = Tally::default();
    restore_notes(db, principal, archive, here, now, &mut tally)?;
    restore_bookmarks(db, principal, archive, here, now, &mut tally)?;
    restore_places(db, principal, archive, here, &mut tally)?;
    restore_marks(db, principal, archive, here, now, &mut tally)?;
    restore_chapters(db, principal, archive, here, now, &mut tally)?;
    restore_time(db, principal, archive, here, now, &mut tally)?;
    restore_goals(db, principal, archive, now, &mut tally)?;
    restore_shelves(db, principal, archive, now, &mut tally)?;
    let Tally { mut report, missing } = tally;
    report.missing_books = missing;
    report.unplaced.truncate(50);
    Ok(report)
}

/// `edition(anchor)`: the book's reading copy here, or the book's title noted as missing.
fn copy<'a>(here: &'a Here<'_>, anchor: &Anchor, tally: &mut Tally) -> Option<&'a (String, String)> {
    let found = here.editions.get(&anchor.book_id);
    if found.is_none() {
        tally.missing(&anchor.title);
    }
    found
}

fn restore_notes(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    for n in &archive.notes {
        let Some((edition, sha)) = copy(here, &n.anchor, tally) else {
            continue;
        };
        let exists: Option<String> = db
            .query_row("SELECT principal_id FROM reader_note WHERE id=?", [&n.id], |r| r.get(0))
            .optional()?;
        if exists.as_deref() == Some(principal) {
            tally.report.already_here += 1;
            continue;
        }
        let Some(at) = place(db, edition, *sha == n.anchor.edition_sha256, &n.anchor, &n.quote)? else {
            tally.unplaced(&n.quote);
            continue;
        };
        let input = notes::Input {
            href: at.href,
            start: at.start,
            end: at.end,
            quote: n.quote.clone(),
            body: n.body.clone(),
            chapter: n.chapter,
            id: exists.is_none().then(|| n.id.clone()),
        };
        if notes::validate(&input).is_err() {
            tally.unplaced(&n.quote);
            continue;
        }
        let created = n.created_at.min(now);
        notes::insert_quietly(db, principal, &n.anchor.book_id, edition, &input, created)?;
        tally.report.notes += 1;
    }
    Ok(())
}

fn restore_bookmarks(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    for b in &archive.bookmarks {
        let Some((edition, sha)) = copy(here, &b.anchor, tally) else {
            continue;
        };
        let point = Anchor {
            end: b.anchor.start,
            ..b.anchor.clone()
        };
        let Some(at) = place(db, edition, *sha == b.anchor.edition_sha256, &point, &b.excerpt)? else {
            continue;
        };
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at)
             VALUES(?,?,?,?,?,?,?,?,?)",
            params![
                wordperch_accounts::uuid()?,
                principal,
                b.anchor.book_id,
                edition,
                at.href,
                at.start,
                kotlin::take(&b.excerpt, 400),
                b.chapter,
                b.created_at.min(now)
            ],
        )?;
        tally.counted(added, |r| &mut r.bookmarks);
    }
    Ok(())
}

fn restore_places(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    tally: &mut Tally,
) -> Result<()> {
    for p in &archive.places {
        let Some((edition, sha)) = copy(here, &p.anchor, tally) else {
            continue;
        };
        let started = db
            .query_row(
                "SELECT 1 FROM reading_checkpoint WHERE principal_id=? AND edition_id=?",
                [principal, edition.as_str()],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if started {
            tally.report.already_here += 1;
            continue;
        }
        // A place in a different file of the book keeps its chapter, from the chapter's start.
        let Some(text) = text_of(db, edition, &p.anchor.href)? else {
            continue;
        };
        let offset = if *sha == p.anchor.edition_sha256 {
            p.anchor.start.clamp(0, len_i32(&text))
        } else {
            0
        };
        let operation = format!("import-{}", wordperch_accounts::uuid()?);
        let request = CheckpointRequest {
            href: p.anchor.href.clone(),
            offset,
            device: None,
        };
        position::save(db, principal, edition, &operation, 0, &request)?;
        tally.report.places += 1;
    }
    Ok(())
}

/// Marks, then ratings: each for a book the reader can open, unless already set.
fn restore_marks(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    for m in &archive.marks {
        if !["finished", "hidden", "next"].contains(&m.mark.as_str()) {
            continue;
        }
        if !here.visible.contains(&m.book_id) {
            tally.missing(&m.title);
            continue;
        }
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_book_mark(principal_id, book_id, mark, at) VALUES(?,?,?,?)",
            params![principal, m.book_id, m.mark, m.at.min(now)],
        )?;
        tally.counted(added, |r| &mut r.marks);
    }
    for rating in &archive.ratings {
        if !["loved", "liked", "not"].contains(&rating.rating.as_str()) {
            continue;
        }
        if !here.visible.contains(&rating.book_id) {
            tally.missing(&rating.title);
            continue;
        }
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_book_rating(principal_id, book_id, rating, at) VALUES(?,?,?,?)",
            params![principal, rating.book_id, rating.rating, rating.at.min(now)],
        )?;
        tally.counted(added, |r| &mut r.ratings);
    }
    Ok(())
}

fn restore_chapters(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    for c in &archive.chapters {
        if !["page", "focus", "listen", "tv", "coverage"].contains(&c.mode.as_str()) {
            continue;
        }
        let Some((edition, _)) = here.editions.get(&c.book_id) else {
            tally.missing(&c.title);
            continue;
        };
        if position::section_text(db, edition, &c.href)?.is_none() {
            continue;
        }
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_chapter_completion(principal_id, edition_id, href, completed_at, mode) VALUES(?,?,?,?,?)",
            params![principal, edition, c.href, c.completed_at.min(now), c.mode],
        )?;
        tally.counted(added, |r| &mut r.chapters);
    }
    Ok(())
}

/// Reading time by hour, then finishes.
fn restore_time(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    for t in &archive.reading_time {
        if !here.visible.contains(&t.book_id) {
            tally.missing(&t.title);
            continue;
        }
        if !(0..=now / 3600).contains(&t.hour) || !(0..=3_600_000).contains(&t.millis) || t.words < 0 {
            continue;
        }
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_reading_time(principal_id, book_id, hour, millis, words) VALUES(?,?,?,?,?)",
            params![principal, t.book_id, t.hour, t.millis, t.words],
        )?;
        tally.counted(added, |r| &mut r.reading_time);
    }
    for f in &archive.finishes {
        if !here.visible.contains(&f.book_id) {
            tally.missing(&f.title);
            continue;
        }
        if !(stats::EARLIEST_FINISH..=now).contains(&f.at) {
            continue;
        }
        let source = if ["mark", "reader"].contains(&f.source.as_str()) {
            f.source.as_str()
        } else {
            "import"
        };
        let added = db.execute(
            "INSERT OR IGNORE INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,?)",
            params![principal, f.book_id, f.at, source],
        )?;
        tally.counted(added, |r| &mut r.finishes);
    }
    Ok(())
}

fn restore_goals(db: &Connection, principal: &str, archive: &Incoming, now: i64, tally: &mut Tally) -> Result<()> {
    let Some(g) = &archive.goals else {
        return Ok(());
    };
    let change = stats::GoalsChange {
        books_per_year: g.books_per_year,
        minutes_per_day: g.minutes_per_day,
        revision: 0,
    };
    if !change.valid() || (g.books_per_year.is_none() && g.minutes_per_day.is_none()) {
        return Ok(());
    }
    if stats::goals(db, principal)?.revision == 0 {
        stats::set_goals(db, principal, &change, now)?;
        tally.report.goals = 1;
    } else {
        tally.report.already_here += 1;
    }
    Ok(())
}

/// A shelf the reader already has by that name and kind stays as it is; a collection keeps books not here yet.
fn restore_shelves(db: &Connection, principal: &str, archive: &Incoming, now: i64, tally: &mut Tally) -> Result<()> {
    let mut have: HashSet<(String, String)> = shelves::list(db, principal, "", None)?
        .mine
        .into_iter()
        .map(|s| (s.kind, s.name.to_lowercase()))
        .collect();
    for a in &archive.shelves {
        let input = shelves::Input {
            kind: a.kind.clone(),
            name: a.name.clone(),
            description: a.description.clone(),
            rules: a.rules.clone(),
            sort: Some(a.sort.clone()),
            shared: a.shared,
            home: a.home,
        };
        if !input.valid() {
            continue;
        }
        if !have.insert((a.kind.clone(), kotlin::trim(&a.name).to_lowercase())) {
            tally.report.already_here += 1;
            continue;
        }
        let made = match shelves::create(db, principal, &input, now) {
            Ok(made) => made,
            Err(Error::Failure("shelf_limit")) => break,
            Err(e) => return Err(e),
        };
        let mut seen = HashSet::new();
        let books: Vec<&String> = a
            .books
            .iter()
            .filter(|b| seen.insert(b.as_str()))
            .take(shelves::MAX_BOOKS)
            .collect();
        for chunk in books.chunks(500) {
            let add: Vec<String> = chunk
                .iter()
                .filter(|b| !kotlin::is_blank(b) && kotlin::utf16_len(b) <= 200)
                .map(|b| (*b).clone())
                .collect();
            if add.is_empty() {
                continue;
            }
            let change = shelves::BooksChange {
                add,
                remove: Vec::new(),
            };
            shelves::change_books(db, principal, &made.id, &change, now)?;
        }
        tally.report.shelves += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack_reads_plain_zips_and_leaves_odd_ones_to_kotlin() {
        let json = br#"{"format":"wordperch-reader-archive"}"#.to_vec();
        let entries = vec![
            ("notes/a.md".to_owned(), b"# A".to_vec()),
            ("x/wordperch.json".to_owned(), json.clone()),
        ];
        let zip = crate::zip::write(&entries, 0).expect("a zip");
        assert!(matches!(unpack(&zip), Unpacked::Text(t) if t.as_bytes() == json.as_slice()));
        let only = crate::zip::write(&[("notes.md".to_owned(), b"x".to_vec())], 0).expect("a zip");
        assert!(matches!(unpack(&only), Unpacked::Missing));
        let mut broken = zip.clone();
        broken[14] ^= 1;
        assert!(matches!(unpack(&broken), Unpacked::Kotlin));
        let mut described = zip;
        described[6] |= 8;
        assert!(matches!(unpack(&described), Unpacked::Kotlin));
        assert!(matches!(unpack(b"{}"), Unpacked::Text(_)));
        assert!(matches!(unpack(b"PK\x05\x06 not entries"), Unpacked::Missing));
        assert!(matches!(unpack(&[0xff, 0xfe, b'{', b'}']), Unpacked::Kotlin));
    }

    #[test]
    fn needles_lose_spaces_and_a_closing_ellipsis() {
        let units = needle("  The lamp burned…  ");
        assert_eq!(String::from_utf16_lossy(&units), "The lamp burned");
        assert_eq!(needle("word …").len(), 4);
        assert_eq!(needle(&"x".repeat(500)).len(), 400);
    }

    #[test]
    fn books_put_those_with_places_first() {
        let archive: Incoming = serde_json::from_str(
            r#"{"marks":[{"bookId":"m","title":"M","mark":"next","at":1}],
                "notes":[{"id":"n","anchor":{"bookId":"a","title":"A","editionSha256":"","href":"h","start":0,"end":1},
                          "quote":"q","body":"","createdAt":1,"updatedAt":1,"unknown":true}],
                "finishes":[{"bookId":"a","title":"A","at":1,"source":"mark"}], "extra": 1}"#,
        )
        .expect("an archive");
        assert_eq!(archive.books(), ["a", "m"]);
        assert_eq!(archive.with_places(), ["a"]);
    }

    #[test]
    fn parse_refuses_another_format_and_leaves_odd_json_to_kotlin() {
        assert!(matches!(parse("{}"), Ok(Parsed::Read(_))));
        assert!(matches!(
            parse(r#"{"version":2}"#),
            Err(Error::Failure("invalid_archive"))
        ));
        assert!(matches!(
            parse(r#"{"format":"other"}"#),
            Err(Error::Failure("invalid_archive"))
        ));
        assert!(matches!(parse(r#"{"version":"1"}"#), Ok(Parsed::Kotlin)));
        assert!(matches!(parse("not json"), Ok(Parsed::Kotlin)));
        let shelf = r#"{"shelves":[{"kind":"smart","name":"S","rules":{"formats":["epub"],"later":1}}]}"#;
        let Ok(Parsed::Read(archive)) = parse(shelf) else {
            panic!("a shelf with an unknown rule reads");
        };
        assert_eq!(
            archive.shelves[0].rules.as_ref().map(|r| r.formats.clone()),
            Some(vec!["epub".to_owned()])
        );
        assert_eq!(archive.shelves[0].sort, "added");
    }
}

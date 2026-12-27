mod service;

use std::collections::HashSet;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};
use wordperch_core::utf16;
use wordperch_library_api::{notes, shelves};
use wordperch_store::{Error, Result};

use crate::archive::FORMAT;
use crate::{position, stats};
pub use wordperch_reading_api::restore::{
    Anchor, Bookmark, Chapter, Finish, Goals, Here, Incoming, Mark, Note, Place, Rating, ReadingTime, Report, Shelf,
    Unpacked,
};

const MAX_ITEMS: usize = 50_000;

pub fn unpack(upload: &[u8]) -> Unpacked {
    if !(upload.len() > 4 && upload.starts_with(b"PK")) {
        return Unpacked::Text(wordperch_core::java::utf8::lossy(upload));
    }
    match crate::unzip::archive_text(upload) {
        Ok(Some(text)) => Unpacked::Text(text),
        Ok(None) => Unpacked::Missing,
        Err(crate::unzip::Thrown(message)) => Unpacked::Thrown(message),
    }
}

pub fn parse(text: &str) -> Result<Incoming> {
    let invalid = || Error::Failure("invalid_archive");
    let archive: Incoming = wordperch_core::json::from_str_ignoring_unknown_keys(text).map_err(|_| invalid())?;
    let count = archive.notes.len()
        + archive.bookmarks.len()
        + archive.places.len()
        + archive.marks.len()
        + archive.ratings.len()
        + archive.chapters.len()
        + archive.music.len()
        + archive.recordings.iter().map(|r| 1 + r.music.len()).sum::<usize>();
    if archive.format != FORMAT || archive.version != 1 || count > MAX_ITEMS {
        return Err(invalid());
    }
    Ok(archive)
}

fn text_of(db: &Connection, edition: &str, href: &str) -> Result<Option<Vec<u16>>> {
    Ok(position::section_text(db, edition, href)?.map(|text| text.encode_utf16().collect()))
}

fn hrefs(db: &Connection, edition: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached("SELECT href FROM reading_resource WHERE edition_id=?")?
        .query_map([edition], |r| r.get(0))?
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub href: String,
    pub start: i32,
    pub end: i32,
}

fn needle(words: &str) -> Vec<u16> {
    let mut units: Vec<u16> = utf16::trim(words).encode_utf16().collect();
    if units.last() == Some(&0x2026) {
        units.pop();
    }
    units.truncate(400);
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(utf16::is_whitespace);
    let start = units.iter().position(|u| !space(u)).unwrap_or(units.len());
    let end = units.iter().rposition(|u| !space(u)).map_or(start, |at| at + 1);
    units.get(start..end.max(start)).unwrap_or_default().to_vec()
}

fn len_i32(units: &[u16]) -> i32 {
    i32::try_from(units.len()).unwrap_or(i32::MAX)
}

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

#[derive(Default)]
pub(crate) struct Tally {
    report: Report,
    missing: Vec<String>,
}

impl Tally {
    pub(crate) fn missing(&mut self, title: &str) {
        if !self.missing.iter().any(|t| t == title) {
            self.missing.push(title.to_owned());
        }
    }

    fn unplaced(&mut self, quote: &str) {
        self.report.unplaced.push(utf16::take(quote, 80).into_owned());
    }

    pub(crate) fn counted(&mut self, added: usize, count: fn(&mut Report) -> &mut i32) {
        if added > 0 {
            *count(&mut self.report) += 1;
        } else {
            self.report.already_here += 1;
        }
    }
}

pub fn restore<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    here: &Here<'_>,
    now: i64,
) -> Result<Report> {
    let mut tally = Tally::default();
    restore_notes::<L>(db, principal, archive, here, now, &mut tally)?;
    restore_bookmarks(db, principal, archive, here, now, &mut tally)?;
    restore_places(db, principal, archive, here, &mut tally)?;
    restore_marks(db, principal, archive, here, now, &mut tally)?;
    restore_chapters(db, principal, archive, here, now, &mut tally)?;
    restore_time(db, principal, archive, here, now, &mut tally)?;
    crate::music::restore(db, principal, archive, here, now, &mut tally)?;
    restore_goals(db, principal, archive, now, &mut tally)?;
    restore_shelves::<L>(db, principal, archive, now, &mut tally)?;
    let Tally { mut report, missing } = tally;
    report.missing_books = missing;
    report.unplaced.truncate(50);
    Ok(report)
}

fn copy<'a>(here: &'a Here<'_>, anchor: &Anchor, tally: &mut Tally) -> Option<&'a (String, String)> {
    let found = here.editions.get(&anchor.book_id);
    if found.is_none() {
        tally.missing(&anchor.title);
    }
    found
}

fn restore_notes<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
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
            .query_row_cached("SELECT principal_id FROM reader_note WHERE id=?", [&n.id], |r| r.get(0))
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
            author: n.author.clone(),
        };
        if L::validate_note(&input).is_err() {
            tally.unplaced(&n.quote);
            continue;
        }
        let created = n.created_at.min(now);
        L::insert_note_quietly(db, principal, &n.anchor.book_id, edition, &input, created)?;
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
                wordperch_store::uuid()?,
                principal,
                b.anchor.book_id,
                edition,
                at.href,
                at.start,
                utf16::take(&b.excerpt, 400),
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
            .query_row_cached(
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
        let Some(text) = text_of(db, edition, &p.anchor.href)? else {
            continue;
        };
        let offset = if *sha == p.anchor.edition_sha256 {
            p.anchor.start.clamp(0, len_i32(&text))
        } else {
            0
        };
        let operation = format!("import-{}", wordperch_store::uuid()?);
        let request = CheckpointRequest {
            href: p.anchor.href.clone(),
            offset,
            device: None,
            reading: Reading::default(),
        };
        position::save(db, principal, edition, &operation, 0, &request)?;
        tally.report.places += 1;
    }
    Ok(())
}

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

fn restore_shelves<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    archive: &Incoming,
    now: i64,
    tally: &mut Tally,
) -> Result<()> {
    let mut have: HashSet<(String, String)> = L::shelves(db, principal, "", None)?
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
        if !L::shelf_input_valid(&input) {
            continue;
        }
        if !have.insert((a.kind.clone(), utf16::trim(&a.name).to_lowercase())) {
            tally.report.already_here += 1;
            continue;
        }
        let made = match L::create_shelf(db, principal, &input, now) {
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
                .filter(|b| !utf16::is_blank(b) && utf16::utf16_len(b) <= 200)
                .map(|b| (*b).clone())
                .collect();
            if add.is_empty() {
                continue;
            }
            let change = shelves::BooksChange {
                add,
                remove: Vec::new(),
            };
            L::change_shelf_books(db, principal, &made.id, &change, now)?;
        }
        tally.report.shelves += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack_reads_zips_and_text() {
        let json = br#"{"format":"wordperch-reader-archive"}"#.to_vec();
        let entries = vec![
            ("notes/a.md".to_owned(), b"# A".to_vec()),
            ("x/wordperch.json".to_owned(), json.clone()),
        ];
        let zip = wordperch_core::zip::write(&entries, 0).expect("a zip");
        assert!(matches!(unpack(&zip), Unpacked::Text(t) if t.as_bytes() == json.as_slice()));
        let only = wordperch_core::zip::write(&[("notes.md".to_owned(), b"x".to_vec())], 0).expect("a zip");
        assert!(matches!(unpack(&only), Unpacked::Missing));
        let mut broken = zip.clone();
        broken[14] ^= 1;
        assert!(matches!(unpack(&broken), Unpacked::Thrown(Some(m)) if m.starts_with("invalid entry CRC")));
        let mut described = zip;
        described[6] |= 8;
        assert!(matches!(unpack(&described), Unpacked::Thrown(Some(m)) if m.starts_with("invalid entry size")));
        assert!(matches!(unpack(b"{}"), Unpacked::Text(_)));
        assert!(matches!(unpack(b"PK\x05\x06 not entries"), Unpacked::Missing));
        assert!(matches!(unpack(&[0xff, 0xfe, b'{', b'}']), Unpacked::Text(t) if t == "\u{fffd}\u{fffd}{}"));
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
    fn parse_reads_leniently_and_refuses_another_format() {
        assert!(parse("{}").is_ok());
        for refused in [
            r#"{"version":2}"#,
            r#"{"format":"other"}"#,
            "not json",
            "{",
            "",
            r#"{"version":1,}"#,
        ] {
            assert!(
                matches!(parse(refused), Err(Error::Failure("invalid_archive"))),
                "{refused}"
            );
        }
        assert!(parse(r#"{"version":"1","x":{a b c}}"#).is_ok());
        let shelf = r#"{"shelves":[{"kind":"smart","name":"S","rules":{"formats":["epub"],"later":{a}}}]}"#;
        let Ok(archive) = parse(shelf) else {
            panic!("a shelf with an unknown rule reads");
        };
        assert_eq!(
            archive.shelves[0].rules.as_ref().map(|r| r.formats.clone()),
            Some(vec!["epub".to_owned()])
        );
        assert_eq!(archive.shelves[0].sort, "added");
    }
}

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rusqlite::{Connection, params};
use sha2::{Digest as _, Sha256};
use wordperch_content::audiobook::Recording;
use wordperch_content::blocks::hex;
use wordperch_folders_api::audio::AudioFile;
use wordperch_store::{Error, Result};

use crate::grouping::{self, Book, Heard, Part};
use crate::places;

struct Row {
    heard: Heard,
    placed: bool,
    recording: Option<String>,
}

fn rows(db: &Connection, connection: &str) -> Result<Vec<Row>> {
    let mut query = db.prepare(
        "SELECT path,stamp,bytes,mark,told,placed,recording_id FROM audiobook_file WHERE connection_id=? ORDER BY path",
    )?;
    let mut found = query.query([connection])?;
    let mut rows = Vec::new();
    while let Some(r) = found.next()? {
        let told: Option<Recording> = r
            .get::<_, Option<String>>(4)?
            .and_then(|told| serde_json::from_str(&told).ok());
        rows.push(Row {
            heard: Heard {
                path: r.get(0)?,
                stamp: r.get(1)?,
                bytes: r.get(2)?,
                mark: r.get(3)?,
                told,
            },
            placed: r.get(5)?,
            recording: r.get(6)?,
        });
    }
    Ok(rows)
}

struct Before {
    by_path: HashMap<String, String>,
    by_mark: HashMap<String, String>,
    files: HashMap<String, usize>,
    settled: HashSet<String>,
    covers: HashMap<String, Option<String>>,
}

impl Before {
    fn new(db: &Connection, connection: &str, rows: &[Row], there: &BTreeSet<&str>) -> Result<Self> {
        let mut before = Self {
            by_path: HashMap::new(),
            by_mark: HashMap::new(),
            files: HashMap::new(),
            settled: HashSet::new(),
            covers: HashMap::new(),
        };
        let mut gone = db.prepare(
            "SELECT p.mark,r.id FROM audiobook_part p JOIN audiobook_recording r ON r.id=p.recording_id
             JOIN audiobook b ON b.id=r.audiobook_id WHERE b.connection_id=? AND b.missing_since IS NOT NULL",
        )?;
        for found in gone.query_map([connection], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (mark, recording) = found?;
            before.by_mark.insert(mark, recording);
        }
        let mut covers = db.prepare(
            "SELECT r.id,b.cover FROM audiobook_recording r JOIN audiobook b ON b.id=r.audiobook_id
             WHERE b.connection_id=? AND b.missing_since IS NULL",
        )?;
        for found in covers.query_map([connection], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (recording, cover) = found?;
            before.covers.insert(recording, cover);
        }
        for row in rows {
            let Some(recording) = &row.recording else {
                continue;
            };
            *before.files.entry(recording.clone()).or_default() += 1;
            if !there.contains(row.heard.path.as_str()) {
                before.by_mark.insert(row.heard.mark.clone(), recording.clone());
                continue;
            }
            before.by_path.insert(row.heard.path.clone(), recording.clone());
            if row.placed {
                before.settled.insert(row.heard.path.clone());
            }
        }
        Ok(before)
    }

    fn likely(&self, book: &Book, marks: &HashMap<&str, &str>) -> Option<(usize, String)> {
        let mut votes: BTreeMap<&str, usize> = BTreeMap::new();
        for path in &book.files {
            let mark = marks.get(path.as_str()).and_then(|mark| self.by_mark.get(*mark));
            if let Some(recording) = self.by_path.get(path).or(mark) {
                *votes.entry(recording).or_default() += 1;
            }
        }
        votes
            .into_iter()
            .max_by_key(|(_, votes)| *votes)
            .map(|(recording, votes)| (votes, recording.to_owned()))
    }

    fn unchanged(&self, book: &Book, recording: &str) -> bool {
        self.files.get(recording) == Some(&book.files.len())
            && self.covers.get(recording) == Some(&book.cover)
            && book
                .files
                .iter()
                .all(|path| self.settled.contains(path) && self.by_path.get(path).is_some_and(|of| of == recording))
    }
}

fn version(parts: &[Part]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.file.mark.as_bytes());
        hash.update([0]);
    }
    hex(hash.finalize().get(..16).unwrap_or_default())
}

fn store(db: &Connection, connection: &str, book: &Book, known: Option<&str>, now: i64) -> Result<String> {
    let authors = serde_json::to_string(&book.authors).map_err(|_| Error::Failure("invalid_audiobook"))?;
    let recording = match known {
        Some(recording) => recording.to_owned(),
        None => wordperch_store::uuid()?,
    };
    if known.is_some() {
        db.execute(
            "UPDATE audiobook SET title=?,authors=?,series=?,series_number=?,language=?,about=?,year=?,isbn=?,cover=?,missing_since=NULL
             WHERE id=(SELECT audiobook_id FROM audiobook_recording WHERE id=?)",
            params![
                book.title,
                authors,
                book.series,
                book.series_number,
                book.language,
                book.about,
                book.year,
                book.isbn,
                book.cover,
                recording
            ],
        )?;
        db.execute(
            "UPDATE audiobook_recording SET narrator=?,state=?,left_out=?,length_ms=?,version=? WHERE id=?",
            params![
                book.narrator,
                book.state.word(),
                book.left_out,
                book.length_ms(),
                version(&book.parts),
                recording
            ],
        )?;
    } else {
        let id = wordperch_store::uuid()?;
        db.execute(
            "INSERT INTO audiobook(id,connection_id,title,authors,series,series_number,language,about,year,isbn,cover,added_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                id,
                connection,
                book.title,
                authors,
                book.series,
                book.series_number,
                book.language,
                book.about,
                book.year,
                book.isbn,
                book.cover,
                now
            ],
        )?;
        db.execute(
            "INSERT INTO audiobook_recording(id,audiobook_id,narrator,state,left_out,length_ms,version)
             VALUES(?,?,?,?,?,?,?)",
            params![
                recording,
                id,
                book.narrator,
                book.state.word(),
                book.left_out,
                book.length_ms(),
                version(&book.parts)
            ],
        )?;
    }
    Ok(recording)
}

fn store_parts(db: &Connection, connection: &str, book: &Book, recording: &str) -> Result<()> {
    let old = places::parts(db, recording)?;
    db.execute("DELETE FROM audiobook_part WHERE recording_id=?", [recording])?;
    let mut insert = db.prepare_cached(
        "INSERT INTO audiobook_part(recording_id,part,path,stamp,mark,format,bytes,length_ms) VALUES(?,?,?,?,?,?,?,?)",
    )?;
    for (number, part) in (0u32..).zip(&book.parts) {
        let file = &part.file;
        insert.execute(params![
            recording,
            number,
            file.path,
            file.stamp,
            file.mark,
            part.format,
            file.bytes,
            part.length_ms
        ])?;
    }
    let mut insert = db.prepare_cached(
        "INSERT INTO audiobook_chapter(recording_id,chapter,title,part,start_ms,end_ms) VALUES(?,?,?,?,?,?)",
    )?;
    for (number, chapter) in (0u32..).zip(&book.chapters) {
        insert.execute(params![
            recording,
            number,
            chapter.title,
            chapter.part,
            chapter.start_ms,
            chapter.end_ms
        ])?;
    }
    let mut place =
        db.prepare_cached("UPDATE audiobook_file SET placed=1,recording_id=? WHERE connection_id=? AND path=?")?;
    for path in &book.files {
        place.execute(params![recording, connection, path])?;
    }
    places::carry(db, recording, &old)
}

fn retire(db: &Connection, connection: &str, used: &HashSet<String>, now: i64) -> Result<bool> {
    let mut query = db.prepare(
        "SELECT r.id,b.id,EXISTS(SELECT 1 FROM audiobook_place p WHERE p.recording_id=r.id)
            OR EXISTS(SELECT 1 FROM audiobook_chapter_correction c WHERE c.recording_id=r.id) FROM audiobook_recording r
         JOIN audiobook b ON b.id=r.audiobook_id WHERE b.connection_id=? AND b.missing_since IS NULL",
    )?;
    let listed = query
        .query_map([connection], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut changed = false;
    for (recording, book, kept) in listed {
        if used.contains(&recording) {
            continue;
        }
        changed = true;
        if kept {
            db.execute("UPDATE audiobook SET missing_since=? WHERE id=?", params![now, book])?;
        } else {
            db.execute("DELETE FROM audiobook WHERE id=?", [book])?;
        }
    }
    Ok(changed)
}

pub(crate) fn run(
    db: &Connection,
    connection: &str,
    files: &[AudioFile],
    pictures: &[String],
    now: i64,
) -> Result<bool> {
    let there: BTreeSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let rows = rows(db, connection)?;
    let before = Before::new(db, connection, &rows, &there)?;
    for row in rows.iter().filter(|row| !there.contains(row.heard.path.as_str())) {
        db.execute(
            "DELETE FROM audiobook_file WHERE connection_id=? AND path=?",
            params![connection, row.heard.path],
        )?;
    }
    let present: Vec<Heard> = rows
        .into_iter()
        .map(|row| row.heard)
        .filter(|heard| there.contains(heard.path.as_str()))
        .collect();
    let books = grouping::books(present.clone(), pictures);
    let marks: HashMap<&str, &str> = present
        .iter()
        .map(|heard| (heard.path.as_str(), heard.mark.as_str()))
        .collect();
    let mut books: Vec<(Option<(usize, String)>, Book)> = books
        .into_iter()
        .map(|book| (before.likely(&book, &marks), book))
        .collect();
    books.sort_by_key(|(likely, _)| std::cmp::Reverse(likely.as_ref().map_or(0, |(votes, _)| *votes)));
    let mut used = HashSet::new();
    let mut changed = false;
    for (likely, book) in &books {
        let known = likely
            .as_ref()
            .map(|(_, recording)| recording.as_str())
            .filter(|recording| !used.contains(*recording));
        if let Some(known) = known
            && before.unchanged(book, known)
        {
            used.insert(known.to_owned());
            continue;
        }
        let recording = store(db, connection, book, known, now)?;
        store_parts(db, connection, book, &recording)?;
        used.insert(recording);
        changed = true;
    }
    Ok(retire(db, connection, &used, now)? || changed)
}

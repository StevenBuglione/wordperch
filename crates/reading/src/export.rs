mod intelligence;
mod markdown;
mod service;

use std::fmt::Write as _;

use rusqlite::Connection;
use wordperch_core::{java, utf16};
use wordperch_store::{Error, Result};

use crate::archive::{self, cell, int};
use crate::called::Called;
use crate::text;

use wordperch_reading_api::export::word_perch;
pub use wordperch_reading_api::export::{File, Options, Others};

pub fn options_checked(this: &Options) -> Result<Options> {
    let book_ok = this
        .book
        .as_deref()
        .is_none_or(|b| (1..=64).contains(&utf16::utf16_len(b)));
    if !["zip", "markdown", "json"].contains(&this.format.as_str()) || !book_ok {
        return Err(Error::Failure("invalid_export"));
    }
    let cleaned: String = this
        .folder
        .chars()
        .map(|c| {
            if "/:*?\"<>|".contains(c) || c <= '\u{1f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let name = utf16::trim(&text::collapse_spaces(&cleaned))
        .trim_matches('.')
        .to_owned();
    let name = utf16::take(&name, 60).into_owned();
    Ok(Options {
        folder: if name.is_empty() { word_perch() } else { name },
        ..this.clone()
    })
}

pub fn file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|#^[]".contains(c) || c <= '\u{1f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let name = utf16::trim(&text::collapse_spaces(&cleaned))
        .trim_matches('.')
        .to_owned();
    let name = utf16::take(&name, 80).into_owned();
    if name.is_empty() { "Untitled".into() } else { name }
}

pub fn tags(body: &str) -> Vec<String> {
    let word = |c: char| text::char_letter_or_digit(c) || c == '_' || c == '-';
    let chars: Vec<char> = body.chars().collect();
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(&here) = chars.get(i) {
        let before = i.checked_sub(1).and_then(|p| chars.get(p)).copied();
        if here != '#' || before.is_some_and(|c| word(c) || c == '&') {
            i += 1;
            continue;
        }
        let rest = chars.get(i + 1..).unwrap_or_default();
        let length = rest.iter().take_while(|&&c| word(c)).count();
        add_tag(&mut found, rest.get(..length).unwrap_or_default());
        i += 1 + length;
    }
    found
}

fn add_tag(found: &mut Vec<String>, chars: &[char]) {
    let tag: String = chars.iter().collect();
    let tag = tag.trim_end_matches(['-', '_']);
    if tag.is_empty() || !tag.chars().any(text::char_letter) {
        return;
    }
    let tag = tag.to_lowercase();
    if !found.contains(&tag) {
        found.push(tag);
    }
}

fn utc_date(seconds: i64) -> String {
    java::local_date(seconds.div_euclid(86_400))
}

fn failed(_: serde_json::Error) -> Error {
    Error::Internal("the export could not be written")
}
pub fn export<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    name: &str,
    now: i64,
    options: &Options,
    others: Others,
) -> Result<File> {
    let o = options_checked(options)?;
    let Others {
        notebook,
        recordings,
        helpers,
    } = others;
    let mut names = archive::Names::new(db);
    let full = archive::archive::<L>(db, principal, now)?;
    let full = archive::Archive { recordings, ..full };
    let mut archive = match &o.book {
        Some(book) => full.only(book),
        None => full,
    };
    archive.notebook = notebook.archived;
    archive.helpers = helpers;
    let archive_json = archive::pretty(&archive).map_err(failed)?;
    let stem = match &o.book {
        Some(book) => format!(
            "wordperch-{}",
            file_name(&names.title::<L>(book)?).to_lowercase().replace(' ', "-")
        ),
        None => "wordperch-data".into(),
    };
    if o.format == "json" {
        return Ok(File {
            bytes: archive_json.into_bytes(),
            name: format!("{stem}.json"),
            zip: false,
        });
    }
    if o.format == "markdown" {
        return Ok(File {
            bytes: markdown::markdown::<L>(db, principal, &o, now, &mut names, notebook.pages)?,
            name: format!("{stem}-markdown.zip"),
            zip: true,
        });
    }
    let mut files: Vec<Listed> = Vec::new();
    if o.notes {
        let notes = notes_md::<L>(db, principal, name, &o, &mut names)?;
        files.push((
            "notes.md",
            "Your highlights and notes, by book, with the passages they belong to.",
            notes,
        ));
    }
    if o.reading {
        reading_files::<L>(db, principal, &o, &archive, &mut names, &mut files)?;
    }
    if o.ask {
        intelligence::files::<L>(db, principal, &o, now, &mut names, &mut files)?;
    }
    files.push((
        "wordperch.json",
        "Everything WordPerch can put back, with each note's exact place: import it on any WordPerch server from Settings, Your data.",
        archive_json,
    ));
    let mut listed: Vec<(&str, &str)> = files.iter().map(|(file, about, _)| (*file, *about)).collect();
    if o.notes && !notebook.pages.is_empty() {
        listed.push(("notebook/", "Your notebook's pages, one file each, linked by title."));
    }
    let readme = readme::<L>(&o, now, &listed, &mut names)?;
    let mut entries = vec![("README.txt".to_owned(), readme.into_bytes())];
    entries.extend(
        files
            .into_iter()
            .map(|(file, _, body)| (file.to_owned(), body.into_bytes())),
    );
    if o.notes {
        let pages = notebook.pages.into_iter();
        entries.extend(pages.map(|(file, text)| (format!("notebook/{file}.md"), text.into_bytes())));
    }
    Ok(File {
        bytes: wordperch_core::zip::write(&entries, now).map_err(|_| Error::Internal("the export is too large"))?,
        name: format!("{stem}.zip"),
        zip: true,
    })
}

type Listed = (&'static str, &'static str, String);

fn reading_files<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    archive: &archive::Archive,
    names: &mut archive::Names<'_>,
    files: &mut Vec<Listed>,
) -> Result<()> {
    let csv = reading_csv::<L>(db, principal, o, names)?;
    files.push((
        "reading.csv",
        "Where you are in each book, in WordPerch and in Kavita's own reader.",
        csv,
    ));
    files.push((
        "chapters.csv",
        "The chapters you completed, when, and how.",
        chapters_csv(db, archive)?,
    ));
    if archive.recordings.iter().any(|recording| recording.place.is_some()) {
        files.push((
            "recordings.csv",
            "Where you are in each audiobook.",
            recordings_csv(archive),
        ));
    }
    if o.book.is_none() {
        let list = archive::goodreads(db, principal)?;
        files.push((
            "goodreads.csv",
            "Your finished, current and up-next books, for Goodreads' import.",
            list,
        ));
    }
    Ok(())
}

fn readme<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    o: &Options,
    now: i64,
    files: &[(&str, &str)],
    names: &mut archive::Names<'_>,
) -> Result<String> {
    let book = match &o.book {
        Some(book) => format!(" for {}", names.title::<L>(book)?),
        None => String::new(),
    };
    let listed: Vec<String> = files.iter().map(|(file, about)| format!("{file:<15}{about}")).collect();
    Ok(format!(
        "Your WordPerch data{book}, exported {}.\n\n{}\n\nEverything comes from your own server. WordPerch keeps no copy anywhere else.\n",
        java::instant(now),
        listed.join("\n")
    ))
}

fn notes_md<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    name: &str,
    o: &Options,
    names: &mut archive::Names<'_>,
) -> Result<String> {
    let mut notes = format!("# Notes and highlights\n\nExported for {name} from your WordPerch server.\n");
    let mut statement = db.prepare_cached("SELECT book_id, quote, body, created_at, id, href, start_offset, end_offset, author, edition_id FROM reader_note
         WHERE principal_id=? ORDER BY book_id, href, start_offset")?;
    let mut called = Called::new(db);
    let mut rows = statement.query([principal])?;
    let mut current: Option<String> = None;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|b| *b != book) {
            continue;
        }
        if current.as_ref() != Some(&book) {
            let _ = writeln!(notes, "\n## {}", names.title::<L>(&book)?);
            current = Some(book);
        }
        let quote: String = r.get(1)?;
        let (href, start): (String, i32) = (r.get(5)?, int(r.get(6)?));
        let _ = writeln!(notes, "\n> {}", quote.replace('\n', "\n> "));
        let _ = writeln!(
            notes,
            "<!-- wordperch note {} {} {}-{} -->",
            r.get::<_, String>(4)?,
            href,
            start,
            int(r.get(7)?)
        );
        if let Some(chapter) = called.at(&r.get::<_, String>(9)?, &href, start)? {
            let _ = write!(notes, "\n{}. ", chapter.trim_end_matches('.'));
        }
        notes.push_str(&utc_date(r.get(3)?));
        if let Some(author) = r.get::<_, Option<String>>(8)? {
            let _ = write!(notes, ". Added by {author}");
        }
        notes.push('\n');
        let body: String = r.get(2)?;
        if !utf16::is_blank(&body) {
            let _ = writeln!(notes, "\n{body}");
        }
    }
    Ok(notes)
}

fn reading_csv<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    names: &mut archive::Names<'_>,
) -> Result<String> {
    let wanted = |book: &str| o.book.as_deref().is_none_or(|b| b == book);
    let mut csv = String::from("book,where,progress,last_read\n");
    let mut statement = db.prepare_cached(
        "SELECT e.series_id, c.href, c.saved_at FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
         WHERE c.principal_id=?",
    )?;
    let mut rows = statement.query([principal])?;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if !wanted(&book) {
            continue;
        }
        let saved: Option<i64> = r.get(2)?;
        let at = saved.filter(|t| *t > 0).map_or_else(String::new, java::instant);
        let place = format!("WordPerch, {}", r.get::<_, String>(1)?);
        let _ = writeln!(csv, "{},{},,{at}", cell(&names.title::<L>(&book)?), cell(&place));
    }
    let mut statement = db.prepare_cached(
        "SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p JOIN catalog_book b
           ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
         WHERE p.principal_id=? AND p.pages_read > 0",
    )?;
    let mut rows = statement.query([principal])?;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if !wanted(&book) {
            continue;
        }
        let read = int(r.get::<_, Option<i64>>(1)?.unwrap_or(0));
        let pages = int(r.get::<_, Option<i64>>(2)?.unwrap_or(0));
        let percent = if pages > 0 {
            format!("{}%", read.wrapping_mul(100) / pages)
        } else {
            String::new()
        };
        let last = jdbc_string(r.get_ref(3)?);
        let place = format!("Kavita, page {read} of {pages}");
        let _ = writeln!(
            csv,
            "{},{},{percent},{last}",
            cell(&names.title::<L>(&book)?),
            cell(&place)
        );
    }
    Ok(csv)
}

fn jdbc_string(value: rusqlite::types::ValueRef<'_>) -> String {
    match value {
        rusqlite::types::ValueRef::Null => String::new(),
        rusqlite::types::ValueRef::Integer(i) => i.to_string(),
        rusqlite::types::ValueRef::Real(f) => java::double_to_string(f),
        rusqlite::types::ValueRef::Text(t) | rusqlite::types::ValueRef::Blob(t) => {
            String::from_utf8_lossy(t).into_owned()
        }
    }
}

fn recordings_csv(archive: &archive::Archive) -> String {
    let mut csv = String::from("book,read_by,file,time,saved\n");
    for recording in &archive.recordings {
        let Some(place) = &recording.place else {
            continue;
        };
        let seconds = place.at_ms.max(0) / 1_000;
        let _ = writeln!(
            csv,
            "{},{},{},{}:{:02}:{:02},{}",
            cell(&recording.title),
            cell(recording.narrator.as_deref().unwrap_or("")),
            i64::from(place.part) + 1,
            seconds / 3_600,
            seconds / 60 % 60,
            seconds % 60,
            java::instant(place.saved_at)
        );
    }
    csv
}

fn chapters_csv(db: &Connection, archive: &archive::Archive) -> Result<String> {
    let mut csv = String::from("book,chapter_file,completed,how,chapter\n");
    let mut called = Called::new(db);
    for c in &archive.chapters {
        let how = match c.mode.as_str() {
            "page" => "Complete chapter",
            "focus" => "Focus",
            "listen" => "Listen",
            "tv" => "TV",
            _ => "Read through",
        };
        let chapter = called.within(&c.edition, &c.href)?.join("; ");
        let _ = writeln!(
            csv,
            "{},{},{},{how},{}",
            cell(&c.title),
            cell(&c.href),
            java::instant(c.completed_at),
            cell(&chapter)
        );
    }
    Ok(csv)
}

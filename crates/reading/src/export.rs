mod intelligence;
mod markdown;
mod service;

use std::fmt::Write as _;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_core::{gone, java, utf16};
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
            o.language.pick(
                "Your highlights and notes, by book, with the passages they belong to.",
                "Tus resaltados y notas, por libro, con los pasajes a los que pertenecen.",
            ),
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
        o.language.pick(
            "Everything WordPerch can put back, with each note's exact place: import it on any WordPerch server from Settings, Your data.",
            "Todo lo que WordPerch puede recuperar, con el lugar exacto de cada nota: impórtalo en cualquier servidor WordPerch desde Ajustes, Tus datos.",
        ),
        archive_json,
    ));
    let entries = entries::<L>(&o, now, files, notebook.pages, &mut names)?;
    Ok(File {
        bytes: wordperch_core::zip::write(&entries, now).map_err(|_| Error::Internal("the export is too large"))?,
        name: format!("{stem}.zip"),
        zip: true,
    })
}

fn entries<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    o: &Options,
    now: i64,
    files: Vec<Listed>,
    pages: Vec<(String, String)>,
    names: &mut archive::Names<'_>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut listed: Vec<(&str, &str)> = files.iter().map(|(file, about, _)| (*file, *about)).collect();
    if o.notes && !pages.is_empty() {
        let about = o.language.pick(
            "Your notebook's pages, one file each, linked by title.",
            "Las páginas de tu cuaderno, cada una en un archivo y enlazadas por su título.",
        );
        listed.push(("notebook/", about));
    }
    let readme = readme::<L>(o, now, &listed, names)?;
    let mut entries = vec![("README.txt".to_owned(), readme.into_bytes())];
    entries.extend(
        files
            .into_iter()
            .map(|(file, _, body)| (file.to_owned(), body.into_bytes())),
    );
    if o.notes {
        entries.extend(
            pages
                .into_iter()
                .map(|(file, text)| (format!("notebook/{file}.md"), text.into_bytes())),
        );
    }
    Ok(entries)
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
        o.language.pick(
            "Where you are in each book, in WordPerch and in Kavita's own reader.",
            "Por dónde vas en cada libro, en WordPerch y en el lector de Kavita.",
        ),
        csv,
    ));
    files.push((
        "chapters.csv",
        o.language.pick(
            "The chapters you completed, when, and how.",
            "Los capítulos que terminaste, cuándo y cómo.",
        ),
        chapters_csv(db, archive, o.language)?,
    ));
    if archive.recordings.iter().any(|recording| recording.place.is_some()) {
        files.push((
            "recordings.csv",
            o.language
                .pick("Where you are in each audiobook.", "Por dónde vas en cada audiolibro."),
            recordings_csv(archive),
        ));
    }
    if o.book.is_none() {
        let list = archive::goodreads(db, principal)?;
        files.push((
            "goodreads.csv",
            o.language.pick(
                "Your finished, current and up-next books, for Goodreads' import.",
                "Tus libros terminados, en curso y próximos, para importarlos en Goodreads.",
            ),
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
        Some(book) => format!(
            " {} {}",
            o.language.pick("for", "de"),
            gone::said(names.title::<L>(book)?, o.language)
        ),
        None => String::new(),
    };
    let listed: Vec<String> = files.iter().map(|(file, about)| format!("{file:<15}{about}")).collect();
    let (at, listed) = (java::instant(now), listed.join("\n"));
    Ok(match o.language {
        Language::English => format!(
            "Your WordPerch data{book}, exported {at}.\n\n{listed}\n\nEverything comes from your own server. WordPerch keeps no copy anywhere else.\n"
        ),
        Language::Spanish => format!(
            "Tus datos de WordPerch{book}, exportados {at}.\n\n{listed}\n\nTodo sale de tu propio servidor. WordPerch no guarda ninguna copia en otro sitio.\n"
        ),
    })
}

fn notes_md<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    name: &str,
    o: &Options,
    names: &mut archive::Names<'_>,
) -> Result<String> {
    let mut notes = match o.language {
        Language::English => format!("# Notes and highlights\n\nExported for {name} from your WordPerch server.\n"),
        Language::Spanish => format!("# Notas y resaltados\n\nExportadas para {name} desde tu servidor WordPerch.\n"),
    };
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
            let title = gone::said(names.title::<L>(&book)?, o.language);
            let _ = writeln!(notes, "\n## {title}");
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
            let _ = write!(notes, ". {} {author}", o.language.pick("Added by", "Añadida por"));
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
        let _ = writeln!(
            csv,
            "{},{},,{at}",
            cell(&gone::said(names.title::<L>(&book)?, o.language)),
            cell(&place)
        );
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
        let place = match o.language {
            Language::English => format!("Kavita, page {read} of {pages}"),
            Language::Spanish => format!("Kavita, página {read} de {pages}"),
        };
        let _ = writeln!(
            csv,
            "{},{},{percent},{last}",
            cell(&gone::said(names.title::<L>(&book)?, o.language)),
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

fn chapters_csv(db: &Connection, archive: &archive::Archive, language: Language) -> Result<String> {
    let mut csv = String::from("book,chapter_file,completed,how,chapter\n");
    let mut called = Called::new(db);
    for c in &archive.chapters {
        let how = match c.mode.as_str() {
            "page" => language.pick("Complete chapter", "Capítulo completo"),
            "focus" => language.pick("Focus", "Enfoque"),
            "listen" => language.pick("Listen", "Escuchar"),
            "tv" => "TV",
            _ => language.pick("Read through", "Leído de principio a fin"),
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

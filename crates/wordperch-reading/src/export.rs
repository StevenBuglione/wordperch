//! A reader's export (Kotlin `ReaderAccountStore.export` and `markdown`): everything WordPerch keeps for them, as
//! files they can open anywhere. "zip" is notes, reading, questions and `wordperch.json`; "markdown" is one file per
//! note; "json" is `wordperch.json` alone.
//!
//! Every file's text is written as Kotlin writes it, so the unzipped files are the same byte for byte.

use std::collections::HashSet;
use std::fmt::Write as _;

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wordperch_accounts::{Error, Result};
use wordperch_domain::{java, kotlin};

use crate::archive::{self, cell, int};
use crate::text;

fn zip_format() -> String {
    "zip".into()
}

const fn yes() -> bool {
    true
}

fn word_perch() -> String {
    "WordPerch".into()
}

/// What an export holds (`ExportOptions`), as the reader chose it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(default = "zip_format")]
    pub format: String,
    #[serde(default = "yes")]
    pub notes: bool,
    #[serde(default = "yes")]
    pub reading: bool,
    #[serde(default = "yes")]
    pub ask: bool,
    #[serde(default = "word_perch")]
    pub folder: String,
    #[serde(default)]
    pub book: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            format: zip_format(),
            notes: true,
            reading: true,
            ask: true,
            folder: word_perch(),
            book: None,
        }
    }
}

impl Options {
    /// `ExportOptions.checked()`: a known format, a book ID of 1 to 64 characters, and a folder name a file system
    /// takes (characters it can't hold become spaces, cut to 60, `WordPerch` when nothing is left).
    pub fn checked(&self) -> Result<Self> {
        let book_ok = self
            .book
            .as_deref()
            .is_none_or(|b| (1..=64).contains(&kotlin::utf16_len(b)));
        if !["zip", "markdown", "json"].contains(&self.format.as_str()) || !book_ok {
            return Err(Error::Failure("invalid_export"));
        }
        let cleaned: String = self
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
        let name = kotlin::trim(&text::collapse_spaces(&cleaned))
            .trim_matches('.')
            .to_owned();
        let name = kotlin::take(&name, 60).into_owned();
        Ok(Self {
            folder: if name.is_empty() { word_perch() } else { name },
            ..self.clone()
        })
    }
}

/// An export's bytes, the name to save it as, and whether it is a ZIP (`ExportFile`).
#[derive(Debug, Clone)]
pub struct File {
    pub bytes: Vec<u8>,
    pub name: String,
    pub zip: bool,
}

/// `fileName`: a title a file system takes, at most 80 characters, `Untitled` when nothing is left.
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
    let name = kotlin::trim(&text::collapse_spaces(&cleaned))
        .trim_matches('.')
        .to_owned();
    let name = kotlin::take(&name, 80).into_owned();
    if name.is_empty() { "Untitled".into() } else { name }
}

/// `NoteSuggestionStore.tags`: `#tag` words in a note, lowercased, each once, in order.
pub fn tags(body: &str) -> Vec<String> {
    let word = |c: char| text::char_letter_or_digit(c) || c == '_' || c == '-';
    let chars: Vec<char> = body.chars().collect();
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' && (i == 0 || !word(chars[i - 1]) && chars[i - 1] != '&') {
            let mut j = i + 1;
            while j < chars.len() && word(chars[j]) {
                j += 1;
            }
            let tag: String = chars[i + 1..j].iter().collect();
            let tag = tag.trim_end_matches(['-', '_']);
            if !tag.is_empty() && tag.chars().any(text::char_letter) {
                let tag = tag.to_lowercase();
                if !found.contains(&tag) {
                    found.push(tag);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    found
}

fn utc_date(seconds: i64) -> String {
    java::local_date(seconds.div_euclid(86_400))
}

fn failed(_: serde_json::Error) -> Error {
    Error::Internal("the export could not be written")
}

/// `ReaderAccountStore.export`: the reader's export at `now`, as `options` choose.
pub fn export(db: &Connection, principal: &str, name: &str, now: i64, options: &Options) -> Result<File> {
    let o = options.checked()?;
    let mut names = archive::Names::new(db);
    let full = archive::archive(db, principal, now)?;
    let archive = match &o.book {
        Some(book) => full.only(book),
        None => full,
    };
    let archive_json = archive::pretty(&archive).map_err(failed)?;
    let stem = match &o.book {
        Some(book) => format!(
            "wordperch-{}",
            file_name(&names.title(book)?).to_lowercase().replace(' ', "-")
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
            bytes: markdown(db, principal, &o, now, &mut names)?,
            name: format!("{stem}-markdown.zip"),
            zip: true,
        });
    }
    let mut files: Vec<(&str, &str, String)> = Vec::new();
    if o.notes {
        let notes = notes_md(db, principal, name, &o, &mut names)?;
        files.push((
            "notes.md",
            "Your highlights and notes, by book, with the passages they belong to.",
            notes,
        ));
    }
    if o.reading {
        let csv = reading_csv(db, principal, &o, &mut names)?;
        files.push((
            "reading.csv",
            "Where you are in each book, in WordPerch and in Kavita's own reader.",
            csv,
        ));
        files.push((
            "chapters.csv",
            "The chapters you completed, when, and how.",
            chapters_csv(&archive),
        ));
        if o.book.is_none() {
            let list = archive::goodreads(db, principal)?;
            files.push((
                "goodreads.csv",
                "Your finished, current and up-next books, for Goodreads' import.",
                list,
            ));
        }
    }
    if o.ask {
        let intelligence = intelligence(db, principal, &o, now, &mut names)?;
        if !intelligence.is_empty() {
            let text = serde_json::to_string(&Value::Object(intelligence)).map_err(failed)?;
            files.push((
                "intelligence.json",
                "Model settings, private books and request history.",
                text,
            ));
        }
        let asks = archive::pretty(&asks(db, principal, &o, &mut names)?).map_err(failed)?;
        files.push((
            "ask.json",
            "The questions you asked and how far each answer was allowed to read. Answers are not kept.",
            asks,
        ));
    }
    files.push((
        "wordperch.json",
        "Everything WordPerch can put back, with each note's exact place: import it on any WordPerch server from Settings, Your data.",
        archive_json,
    ));
    let readme = readme(&o, now, &files, &mut names)?;
    let mut entries = vec![("README.txt".to_owned(), readme.into_bytes())];
    entries.extend(
        files
            .into_iter()
            .map(|(file, _, body)| (file.to_owned(), body.into_bytes())),
    );
    Ok(File {
        bytes: crate::zip::write(&entries, now).map_err(|_| Error::Internal("the export is too large"))?,
        name: format!("{stem}.zip"),
        zip: true,
    })
}

fn readme(o: &Options, now: i64, files: &[(&str, &str, String)], names: &mut archive::Names<'_>) -> Result<String> {
    let book = match &o.book {
        Some(book) => format!(" for {}", names.title(book)?),
        None => String::new(),
    };
    let listed: Vec<String> = files
        .iter()
        .map(|(file, about, _)| format!("{file:<15}{about}"))
        .collect();
    Ok(format!(
        "Your WordPerch data{book}, exported {}.\n\n{}\n\nEverything comes from your own server. WordPerch keeps no copy anywhere else.\n",
        java::instant(now),
        listed.join("\n")
    ))
}

fn notes_md(
    db: &Connection,
    principal: &str,
    name: &str,
    o: &Options,
    names: &mut archive::Names<'_>,
) -> Result<String> {
    let mut notes = format!("# Notes and highlights\n\nExported for {name} from your WordPerch server.\n");
    let mut statement = db.prepare(
        "SELECT book_id, chapter, quote, body, created_at, id, href, start_offset, end_offset FROM reader_note
         WHERE principal_id=? ORDER BY book_id, href, start_offset",
    )?;
    let mut rows = statement.query([principal])?;
    let mut current: Option<String> = None;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|b| *b != book) {
            continue;
        }
        if current.as_ref() != Some(&book) {
            let _ = writeln!(notes, "\n## {}", names.title(&book)?);
            current = Some(book);
        }
        let quote: String = r.get(2)?;
        let _ = writeln!(notes, "\n> {}", quote.replace('\n', "\n> "));
        let _ = writeln!(
            notes,
            "<!-- wordperch note {} {} {}-{} -->",
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            int(r.get(7)?),
            int(r.get(8)?)
        );
        if let Some(chapter) = r.get::<_, Option<i64>>(1)? {
            let _ = write!(notes, "\nChapter {}. ", int(chapter));
        }
        notes.push_str(&utc_date(r.get(4)?));
        notes.push('\n');
        let body: String = r.get(3)?;
        if !kotlin::is_blank(&body) {
            let _ = writeln!(notes, "\n{body}");
        }
    }
    Ok(notes)
}

fn reading_csv(db: &Connection, principal: &str, o: &Options, names: &mut archive::Names<'_>) -> Result<String> {
    let wanted = |book: &str| o.book.as_deref().is_none_or(|b| b == book);
    let mut csv = String::from("book,where,progress,last_read\n");
    let mut statement = db.prepare(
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
        let _ = writeln!(csv, "{},{},,{at}", cell(&names.title(&book)?), cell(&place));
    }
    let mut statement = db.prepare(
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
        let _ = writeln!(csv, "{},{},{percent},{last}", cell(&names.title(&book)?), cell(&place));
    }
    Ok(csv)
}

/// JDBC's `getString(...).orEmpty()`: a column's text, numbers as Java writes them, nothing for NULL.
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

fn chapters_csv(archive: &archive::Archive) -> String {
    let mut csv = String::from("book,chapter_file,completed,how\n");
    for c in &archive.chapters {
        let how = match c.mode.as_str() {
            "page" => "Complete chapter",
            "focus" => "Focus",
            "listen" => "Listen",
            "tv" => "TV",
            _ => "Read through",
        };
        let _ = writeln!(
            csv,
            "{},{},{},{how}",
            cell(&c.title),
            cell(&c.href),
            java::instant(c.completed_at)
        );
    }
    csv
}

fn asks(db: &Connection, principal: &str, o: &Options, names: &mut archive::Names<'_>) -> Result<Vec<Value>> {
    let mut statement = db.prepare(
        "SELECT book_id, question, up_to, created_at FROM ask_history WHERE principal_id=? ORDER BY created_at",
    )?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|b| *b != book) {
            continue;
        }
        let mut ask = Map::new();
        ask.insert("book".into(), Value::String(names.title(&book)?));
        ask.insert("question".into(), Value::String(r.get(1)?));
        if let Some(up_to) = r.get::<_, Option<i64>>(2)? {
            ask.insert("upToChapter".into(), json!(int(up_to)));
        }
        ask.insert("askedAt".into(), Value::String(java::instant(r.get(3)?)));
        out.push(Value::Object(ask));
    }
    Ok(out)
}

fn intelligence(
    db: &Connection,
    principal: &str,
    o: &Options,
    now: i64,
    names: &mut archive::Names<'_>,
) -> Result<Map<String, Value>> {
    let wanted = |book: &str| o.book.as_deref().is_none_or(|b| b == book);
    let mut out = Map::new();
    if o.book.is_none()
        && let Some(settings) = preferences(db, principal)?
    {
        out.insert("preferences".into(), settings);
    }
    let mut statement = db.prepare("SELECT book_id FROM ai_book_policy WHERE principal_id=? AND private=1")?;
    let mut private = Vec::new();
    for book in statement.query_map([principal], |r| r.get::<_, String>(0))? {
        let book = book?;
        if wanted(&book) {
            private.push(Value::String(names.title(&book)?));
        }
    }
    if !private.is_empty() {
        out.insert("privateBooks".into(), Value::Array(private));
    }
    let mut statement = db.prepare(
        "SELECT book_id,task,model,destination,state,started_at FROM ai_operation
         WHERE principal_id=? AND started_at>=? ORDER BY started_at",
    )?;
    let mut rows = statement.query(rusqlite::params![principal, now - 30 * 86_400])?;
    let mut requests = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if !wanted(&book) {
            continue;
        }
        requests.push(json!({
            "book": names.title(&book)?, "task": r.get::<_, String>(1)?, "model": r.get::<_, Option<String>>(2)?,
            "destination": r.get::<_, String>(3)?, "state": r.get::<_, String>(4)?, "startedAt": r.get::<_, i64>(5)?,
        }));
    }
    if !requests.is_empty() {
        out.insert("requests".into(), Value::Array(requests));
    }
    Ok(out)
}

/// When the wording of OpenRouter's free-model disclosure last changed (`Intelligence.FREE_TERMS_SINCE`).
const FREE_TERMS_SINCE: i64 = 1_797_268_027;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelChoice {
    account: String,
    #[serde(default)]
    model: Option<String>,
}

fn auto() -> String {
    "auto".into()
}

/// `IntelligencePreferences` as kotlinx reads it, strictly.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the reader's switches, as Kotlin keeps them"
)]
struct Preferences {
    #[serde(default = "auto")]
    default_model: String,
    #[serde(default)]
    tasks: Map<String, Value>,
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default = "yes")]
    local_only: bool,
    #[serde(default)]
    rank_favorites: bool,
    #[serde(default = "yes")]
    open_router_free_only: bool,
    #[serde(default)]
    open_router_free_model: Option<String>,
    #[serde(default)]
    open_router_free_accepted_at: Option<i64>,
    #[serde(default)]
    chat_favorites: Vec<ModelChoice>,
}

/// The reader's stored model settings, re-encoded as `Json.encodeToString(settings)` writes them (defaults left out),
/// or `None` before they changed any.
fn preferences(db: &Connection, principal: &str) -> Result<Option<Value>> {
    use rusqlite::OptionalExtension as _;
    let row: Option<(i64, String)> = db
        .query_row(
            "SELECT revision,settings FROM ai_preference WHERE principal_id=?",
            [principal],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((_, settings)) = row.filter(|(revision, _)| *revision > 0) else {
        return Ok(None);
    };
    let unread = || Error::Internal("the model settings don't read");
    let p: Preferences = serde_json::from_str(&settings).map_err(|_| unread())?;
    if !p.tasks.values().all(Value::is_string) {
        return Err(unread());
    }
    let mut out = Map::new();
    if p.default_model != "auto" {
        out.insert("defaultModel".into(), Value::String(p.default_model));
    }
    if !p.tasks.is_empty() {
        out.insert("tasks".into(), Value::Object(p.tasks));
    }
    if !p.favorites.is_empty() {
        out.insert("favorites".into(), json!(p.favorites));
    }
    for (key, value, default) in [
        ("localOnly", p.local_only, true),
        ("rankFavorites", p.rank_favorites, false),
        ("openRouterFreeOnly", p.open_router_free_only, true),
    ] {
        if value != default {
            out.insert(key.into(), Value::Bool(value));
        }
    }
    if let Some(model) = p.open_router_free_model {
        out.insert("openRouterFreeModel".into(), Value::String(model));
    }
    if let Some(at) = p.open_router_free_accepted_at.filter(|a| *a >= FREE_TERMS_SINCE) {
        out.insert("openRouterFreeAcceptedAt".into(), json!(at));
    }
    if !p.chat_favorites.is_empty() {
        let choices: Vec<Value> = p
            .chat_favorites
            .into_iter()
            .map(|c| match c.model {
                Some(model) => json!({"account": c.account, "model": model}),
                None => json!({"account": c.account}),
            })
            .collect();
        out.insert("chatFavorites".into(), Value::Array(choices));
    }
    Ok(Some(Value::Object(out)))
}

/// `markdown`: each note as a Markdown file under `folder/<book>/`, and `folder/<book>.md` listing them.
fn markdown(
    db: &Connection,
    principal: &str,
    o: &Options,
    now: i64,
    names: &mut archive::Names<'_>,
) -> Result<Vec<u8>> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut by_book: Vec<(String, Vec<String>)> = Vec::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut statement = db.prepare(
        "SELECT book_id, chapter, quote, body, created_at, id, revision, updated_at FROM reader_note
         WHERE principal_id=? ORDER BY book_id, href, start_offset",
    )?;
    let mut rows = statement.query([principal])?;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|b| *b != book) {
            continue;
        }
        let book_title = names.title(&book)?;
        let title = file_name(&book_title);
        let chapter = r.get::<_, Option<i64>>(1)?.map(int);
        let (quote, body, id): (String, String, String) = (r.get(2)?, r.get(3)?, r.get(5)?);
        let file = note_file(&title, chapter, &quote, &body, &id, &mut used);
        let note = note_md(
            &book_title,
            chapter,
            &quote,
            &body,
            &id,
            int(r.get(6)?),
            r.get(4)?,
            r.get(7)?,
        );
        entries.push((format!("{}/{title}/{file}.md", o.folder), note.into_bytes()));
        match by_book.iter_mut().find(|(t, _)| *t == title) {
            Some((_, files)) => files.push(file),
            None => by_book.push((title, vec![file])),
        }
    }
    for (title, files) in &by_book {
        let listed: Vec<String> = files.iter().map(|f| format!("- [[{title}/{f}|{f}]]")).collect();
        let text = format!(
            "# {title}\n\nExported from your WordPerch server on {}.\n\n{}\n",
            utc_date(now),
            listed.join("\n")
        );
        entries.push((format!("{}/{title}.md", o.folder), text.into_bytes()));
    }
    if by_book.is_empty() {
        entries.push((format!("{}/README.md", o.folder), b"No notes to export yet.\n".to_vec()));
    }
    crate::zip::write(&entries, now).map_err(|_| Error::Internal("the export is too large"))
}

/// A note's file name in its book's folder: its chapter and first words, made unique with its ID's start.
fn note_file(
    title: &str,
    chapter: Option<i32>,
    quote: &str,
    body: &str,
    id: &str,
    used: &mut HashSet<String>,
) -> String {
    let source = if kotlin::is_blank(body) { quote } else { body };
    let stripped = strip_tags(source);
    let words = if kotlin::utf16_len(&stripped) <= 50 {
        stripped
    } else {
        let cut = kotlin::take(&stripped, 50).into_owned();
        match cut.rfind(' ') {
            Some(at) => cut[..at].to_owned(),
            None => cut,
        }
    };
    let words = file_name(&words);
    let mut file = match chapter {
        Some(chapter) => format!("Chapter {chapter} - {words}"),
        None => words,
    };
    if !used.insert(format!("{title}/{file}")) {
        file = format!("{file} {}", kotlin::take(id, 8));
        used.insert(format!("{title}/{file}"));
    }
    file
}

/// `replace(Regex("#[\\p{L}\\p{N}_-]+"), "")`.
fn strip_tags(text: &str) -> String {
    let tagged = |c: char| text::letter(c) || text::number(c) || c == '_' || c == '-';
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' && chars.get(i + 1).is_some_and(|&c| tagged(c)) {
            i += 1;
            while i < chars.len() && tagged(chars[i]) {
                i += 1;
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[allow(
    clippy::too_many_arguments,
    reason = "one note's columns, as Kotlin's builder reads them"
)]
fn note_md(
    book: &str,
    chapter: Option<i32>,
    quote: &str,
    body: &str,
    id: &str,
    revision: i32,
    created: i64,
    updated: i64,
) -> String {
    let yaml = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut text = format!(
        "---\nwordperch_id: {id}\nwordperch_revision: {revision}\nbook: {}\n",
        yaml(book)
    );
    if let Some(chapter) = chapter {
        let _ = writeln!(text, "chapter: {chapter}");
    }
    let tags = tags(body);
    if !tags.is_empty() {
        let _ = writeln!(text, "tags: [{}]", tags.join(", "));
    }
    let _ = writeln!(
        text,
        "created: {}\nupdated: {}\n---\n\n> {}",
        utc_date(created),
        utc_date(updated),
        quote.replace('\n', "\n> ")
    );
    if !kotlin::is_blank(body) {
        let _ = writeln!(text, "\n{body}");
    }
    text
}

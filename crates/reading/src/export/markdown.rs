use std::collections::HashSet;
use std::fmt::Write as _;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_core::{gone, utf16};
use wordperch_store::{Error, Result};

use super::{Options, file_name, int, tags, utc_date};
use crate::called::Called;
use crate::{archive, text};

pub(super) fn markdown<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    now: i64,
    names: &mut archive::Names<'_>,
    pages: Vec<(String, String)>,
) -> Result<Vec<u8>> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut by_book: Vec<(String, Vec<String>)> = Vec::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut statement = db.prepare_cached("SELECT book_id, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=reader_note.edition_id AND c.href=reader_note.href
                AND c.utf16_offset<=reader_note.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), quote, body, created_at, id, revision, updated_at, author, edition_id, href, start_offset FROM reader_note
         WHERE principal_id=? ORDER BY book_id, href, start_offset")?;
    let mut called = Called::new(db);
    let mut rows = statement.query([principal])?;
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|b| *b != book) {
            continue;
        }
        let book_title = gone::said(names.title::<L>(&book)?, o.language);
        let title = file_name(&book_title);
        let chapter = r.get::<_, Option<i64>>(1)?.map(int);
        let (quote, body, id): (String, String, String) = (r.get(2)?, r.get(3)?, r.get(5)?);
        let numbered = chapter.map(|chapter| match o.language {
            Language::English => format!("Chapter {chapter}"),
            Language::Spanish => format!("Capítulo {chapter}"),
        });
        let file = note_file(&title, numbered.as_deref(), &quote, &body, &id, &mut used);
        let author: Option<String> = r.get(8)?;
        let called = called.at(&r.get::<_, String>(9)?, &r.get::<_, String>(10)?, int(r.get(11)?))?;
        let note = note_md(&Note {
            book: &book_title,
            chapter,
            called: called.as_deref(),
            quote: &quote,
            body: &body,
            id: &id,
            revision: int(r.get(6)?),
            created: r.get(4)?,
            updated: r.get(7)?,
            author: author.as_deref(),
        });
        entries.push((format!("{}/{title}/{file}.md", o.folder), note.into_bytes()));
        match by_book.iter_mut().find(|(t, _)| *t == title) {
            Some((_, files)) => files.push(file),
            None => by_book.push((title, vec![file])),
        }
    }
    for (title, files) in &by_book {
        let listed: Vec<String> = files.iter().map(|f| format!("- [[{title}/{f}|{f}]]")).collect();
        let text = format!(
            "# {title}\n\n{} {}.\n\n{}\n",
            o.language.pick(
                "Exported from your WordPerch server on",
                "Exportado desde tu servidor WordPerch el"
            ),
            utc_date(now),
            listed.join("\n")
        );
        entries.push((format!("{}/{title}.md", o.folder), text.into_bytes()));
    }
    if by_book.is_empty() && pages.is_empty() {
        entries.push((
            format!("{}/README.md", o.folder),
            o.language
                .pick("No notes to export yet.\n", "Todavía no hay notas que exportar.\n")
                .into(),
        ));
    }
    let pages = pages.into_iter();
    entries.extend(pages.map(|(file, text)| (format!("{}/Notebook/{file}.md", o.folder), text.into_bytes())));
    wordperch_core::zip::write(&entries, now).map_err(|_| Error::Internal("the export is too large"))
}

fn note_file(
    title: &str,
    numbered: Option<&str>,
    quote: &str,
    body: &str,
    id: &str,
    used: &mut HashSet<String>,
) -> String {
    let source = if utf16::is_blank(body) { quote } else { body };
    let stripped = strip_tags(source);
    let words = if utf16::utf16_len(&stripped) <= 50 {
        stripped
    } else {
        let cut = utf16::take(&stripped, 50).into_owned();
        match cut.rfind(' ') {
            Some(at) => cut[..at].to_owned(),
            None => cut,
        }
    };
    let words = file_name(&words);
    let mut file = match numbered {
        Some(numbered) => format!("{numbered} - {words}"),
        None => words,
    };
    if !used.insert(format!("{title}/{file}")) {
        file = format!("{file} {}", utf16::take(id, 8));
        used.insert(format!("{title}/{file}"));
    }
    file
}

fn strip_tags(text: &str) -> String {
    let tagged = |c: char| text::letter(c) || text::number(c) || c == '_' || c == '-';
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(&here) = chars.get(i) {
        if here == '#' && chars.get(i + 1).is_some_and(|&c| tagged(c)) {
            i += 1;
            while chars.get(i).is_some_and(|&c| tagged(c)) {
                i += 1;
            }
        } else {
            out.push(here);
            i += 1;
        }
    }
    out
}

struct Note<'a> {
    book: &'a str,
    chapter: Option<i32>,
    called: Option<&'a str>,
    quote: &'a str,
    body: &'a str,
    id: &'a str,
    revision: i32,
    created: i64,
    updated: i64,
    author: Option<&'a str>,
}

fn note_md(note: &Note<'_>) -> String {
    let &Note {
        book,
        chapter,
        called,
        quote,
        body,
        id,
        revision,
        created,
        updated,
        author,
    } = note;
    let yaml = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut text = format!(
        "---\nwordperch_id: {id}\nwordperch_revision: {revision}\nbook: {}\n",
        yaml(book)
    );
    if let Some(chapter) = chapter {
        let _ = writeln!(text, "chapter: {chapter}");
    }
    if let Some(called) = called {
        let _ = writeln!(text, "chapter_name: {}", yaml(called));
    }
    if let Some(author) = author {
        let _ = writeln!(text, "author: {}", yaml(author));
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
    if !utf16::is_blank(body) {
        let _ = writeln!(text, "\n{body}");
    }
    text
}

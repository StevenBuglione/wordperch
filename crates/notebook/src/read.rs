use std::collections::HashSet;

use rusqlite::{Row, named_params, params};
use wordperch_contract::types::{NotePage, NotePageCard, NotePageLink, NotePages};
use wordperch_core::utf16;
use wordperch_notebook_api::{Ports, Search};
use wordperch_store::{CachedReads as _, Connection, Result, Sqlite};

use crate::check::{self, INVALID};
use crate::model::{Block, Page, author_of, blocks, clip, live_page, written};
use crate::printed::{self, OF_PAGE, TITLE_OF_PAGE};
use crate::way;

const LISTED: usize = 60;
const PREVIEW: usize = 200;
const LINKED: i64 = 100;
const WORDS: usize = 8;
const ASKED: usize = 100;
const CARD: &str = "p.id, p.title, p.kind, p.book_id, p.layout, p.author, p.revision, p.created_at, p.updated_at";

fn card_row(r: &Row<'_>) -> rusqlite::Result<NotePageCard> {
    let kind: String = r.get(2)?;
    Ok(NotePageCard {
        id: r.get(0)?,
        title: r.get(1)?,
        kind_can_change: check::recasts(&kind),
        kind,
        book: r.get(3)?,
        chapter: r.get(9)?,
        chapter_title: r.get(10)?,
        layout: r.get(4)?,
        author: author_of(&r.get::<_, String>(5)?),
        revision: r.get(6)?,
        preview: String::new(),
        found: None,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

pub(crate) fn bare(page: &Page) -> NotePageCard {
    NotePageCard {
        id: page.id.clone(),
        title: page.title.clone(),
        kind: page.kind.clone(),
        kind_can_change: check::recasts(&page.kind),
        book: page.book.clone(),
        chapter: page.chapter,
        chapter_title: None,
        layout: page.layout.clone(),
        author: page.author,
        revision: page.revision,
        preview: String::new(),
        found: None,
        created_at: page.created_at,
        updated_at: page.updated_at,
    }
}

pub(crate) fn previewed<'a>(texts: impl Iterator<Item = &'a str>) -> String {
    let mut words = String::new();
    for text in texts.filter(|text| !utf16::is_blank(text)) {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(&clip(text, PREVIEW));
        if utf16::utf16_len(&words) >= PREVIEW {
            break;
        }
    }
    utf16::take(&words, PREVIEW).into_owned()
}

fn preview(db: &Connection, page: &str) -> Result<String> {
    let first = db
        .prepare_cached(
            "SELECT substr(text, 1, 1000) FROM notebook_block WHERE page_id=? AND text<>'' ORDER BY sort, id LIMIT 6",
        )?
        .query_map([page], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(previewed(first.iter().map(String::as_str)))
}

pub(crate) fn card(db: &Connection, page: &Page) -> Result<NotePageCard> {
    let mut card = bare(page);
    card.chapter_title = db
        .prepare_cached(&format!("SELECT {TITLE_OF_PAGE} FROM notebook_page p WHERE p.id=?"))?
        .query_row([&page.id], |r| r.get(0))?;
    card.preview = preview(db, &page.id)?;
    Ok(card)
}

pub(crate) fn page(db: &Connection, reader: &str, id: &str) -> Result<NotePage> {
    let page = live_page(db, reader, id)?;
    let blocks = blocks(db, id)?;
    let mut card = bare(&page);
    card.chapter_title = printed::title(db, blocks.iter().map(|block| &block.content))?;
    card.preview = previewed(blocks.iter().map(|block| block.content.text.as_str()));
    Ok(NotePage {
        page: card,
        chapter_titles: printed::titles(db, &blocks)?,
        pairs: Vec::new(),
        blocks: blocks.iter().map(Block::wire).collect(),
        links: links(db, reader, id)?,
        linked_from: linked_from(db, reader, id)?,
        shown_as: way::drawn_as(db, reader, &page.kind, &page.layout)?,
    })
}

fn link_row(r: &Row<'_>) -> rusqlite::Result<NotePageLink> {
    Ok(NotePageLink {
        page: r.get(0)?,
        title: r.get(1)?,
        kind: r.get(2)?,
        book: r.get(3)?,
        block: r.get(4)?,
        text: clip(&r.get::<_, String>(5)?, PREVIEW),
    })
}

fn links(db: &Connection, reader: &str, page: &str) -> Result<Vec<NotePageLink>> {
    Ok(db
        .prepare_cached(
            "SELECT p.id, p.title, p.kind, p.book_id, b.id, substr(b.text, 1, 1000)
             FROM notebook_link l JOIN notebook_page p ON p.id=l.target_id
             JOIN notebook_block b ON b.page_id=l.page_id AND b.id=l.block_id
             WHERE l.page_id=? AND p.principal_id=? AND p.deleted_at IS NULL ORDER BY b.sort, b.id, p.id",
        )?
        .query_map([page, reader], link_row)?
        .collect::<rusqlite::Result<_>>()?)
}

fn linked_from(db: &Connection, reader: &str, page: &str) -> Result<Vec<NotePageLink>> {
    Ok(db
        .prepare_cached(
            "SELECT p.id, p.title, p.kind, p.book_id, b.id, substr(b.text, 1, 1000)
             FROM notebook_link l JOIN notebook_page p ON p.id=l.page_id
             JOIN notebook_block b ON b.page_id=l.page_id AND b.id=l.block_id
             WHERE l.target_id=? AND p.principal_id=? AND p.deleted_at IS NULL
             ORDER BY p.updated_at DESC, p.id, b.sort, b.id LIMIT ?",
        )?
        .query_map(params![page, reader, LINKED], link_row)?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn cursor(at: i64, id: &str) -> String {
    format!("{at}-{id}")
}

pub(crate) fn after(cursor: Option<&str>) -> Result<(i64, String)> {
    let Some(cursor) = cursor else {
        return Ok((i64::MAX, String::new()));
    };
    let (at, id) = cursor.split_once('-').ok_or(INVALID)?;
    Ok((at.parse().map_err(|_| INVALID)?, id.to_owned()))
}

pub(crate) fn books_with_pages(db: &Connection, reader: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT DISTINCT book_id FROM notebook_page
             WHERE principal_id=? AND book_id IS NOT NULL AND deleted_at IS NULL",
        )?
        .query_map([reader], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn same_books<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Vec<String>> {
    let work = P::work(db, book)?;
    let mut same = Vec::new();
    for known in books_with_pages(db, reader)? {
        if P::work(db, &known)? == work {
            same.push(known);
        }
    }
    Ok(same)
}

fn rows_with(db: &Connection, reader: &str, word: &str) -> Result<HashSet<i64>> {
    let long = word.chars().count() >= 3;
    let mut statement = if long {
        db.prepare_cached(
            "SELECT p.row FROM notebook_page p WHERE p.principal_id=?2 AND p.deleted_at IS NULL AND p.row IN
                (SELECT rowid FROM notebook_page_search WHERE notebook_page_search MATCH ?1)
             UNION SELECT p.row FROM notebook_block b JOIN notebook_page p ON p.id=b.page_id
                WHERE p.principal_id=?2 AND p.deleted_at IS NULL AND b.row IN
                (SELECT rowid FROM notebook_block_search WHERE notebook_block_search MATCH ?1)",
        )?
    } else {
        db.prepare_cached(
            "SELECT p.row FROM notebook_page p WHERE p.principal_id=?2 AND p.deleted_at IS NULL AND
                (p.title LIKE ?1 ESCAPE '\\' OR EXISTS
                    (SELECT 1 FROM notebook_block b WHERE b.page_id=p.id AND b.text LIKE ?1 ESCAPE '\\'))",
        )?
    };
    let wanted = if long {
        format!("\"{}\"", word.replace('"', "\"\""))
    } else {
        let word = word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        format!("%{word}%")
    };
    Ok(statement
        .query_map([wanted.as_str(), reader], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn matching(db: &Connection, reader: &str, words: &[String]) -> Result<Vec<i64>> {
    let mut found: Option<HashSet<i64>> = None;
    for word in words {
        let rows = rows_with(db, reader, word)?;
        found = Some(match found {
            None => rows,
            Some(found) => found.intersection(&rows).copied().collect(),
        });
    }
    Ok(found.unwrap_or_default().into_iter().collect())
}

pub(crate) fn line_with(text: &str, words: &[String]) -> Option<String> {
    let line = utf16::lines(text).into_iter().map(utf16::trim).find(|line| {
        let low = line.to_lowercase();
        words.iter().any(|word| low.contains(word))
    })?;
    let low = line.to_lowercase();
    let at = words.iter().filter_map(|word| low.find(word.as_str())).min()?;
    let before = low.get(..at).map_or(0, |text| text.chars().count());
    if before < PREVIEW / 2 {
        return Some(clip(line, PREVIEW));
    }
    let rest: String = line.chars().skip(before.saturating_sub(60)).collect();
    Some(format!("…{}", clip(&rest, PREVIEW - 1)))
}

fn found(db: &Connection, page: &str, words: &[String]) -> Result<Option<String>> {
    let mut statement = db.prepare_cached("SELECT text FROM notebook_block WHERE page_id=? ORDER BY sort, id")?;
    let mut rows = statement.query([page])?;
    while let Some(r) = rows.next()? {
        if let Some(line) = line_with(&r.get::<_, String>(0)?, words) {
            return Ok(Some(line));
        }
    }
    Ok(None)
}

fn wanted(q: Option<&str>) -> Vec<String> {
    let q = utf16::take(q.unwrap_or_default(), ASKED).to_lowercase();
    q.split_whitespace().take(WORDS).map(str::to_owned).collect()
}

#[derive(Default)]
pub(crate) struct Only<'a> {
    pub(crate) books: Option<&'a [String]>,
    pub(crate) kind: Option<&'a str>,
    pub(crate) rows: Option<&'a [i64]>,
    pub(crate) before: Option<&'a str>,
}

pub(crate) fn listed(db: &Connection, reader: &str, only: &Only<'_>, most: usize) -> Result<NotePages> {
    let (at, id) = after(only.before)?;
    let mut statement = if only.books.is_some() {
        db.prepare_cached(&format!(
            "SELECT {CARD}, {OF_PAGE}, {TITLE_OF_PAGE} FROM notebook_page p WHERE p.principal_id=:reader AND p.deleted_at IS NULL
                AND p.book_id IN (SELECT value FROM json_each(:books))
                AND (:kind IS NULL OR p.kind=:kind)
                AND (:rows IS NULL OR p.row IN (SELECT value FROM json_each(:rows)))
                AND (p.updated_at, p.id)<(:at, :id) ORDER BY p.updated_at DESC, p.id DESC LIMIT :most"
        ))?
    } else {
        db.prepare_cached(&format!(
            "SELECT {CARD}, {OF_PAGE}, {TITLE_OF_PAGE} FROM notebook_page p WHERE p.principal_id=:reader AND p.deleted_at IS NULL
                AND :books IS NULL AND (:kind IS NULL OR p.kind=:kind)
                AND (:rows IS NULL OR p.row IN (SELECT value FROM json_each(:rows)))
                AND (p.updated_at, p.id)<(:at, :id) ORDER BY p.updated_at DESC, p.id DESC LIMIT :most"
        ))?
    };
    let mut pages = statement
        .query_map(
            named_params! {
                ":reader": reader,
                ":books": only.books.map(written).transpose()?,
                ":kind": only.kind,
                ":rows": only.rows.map(written).transpose()?,
                ":at": at,
                ":id": id,
                ":most": i64::try_from(most).unwrap_or(i64::MAX).saturating_add(1),
            },
            card_row,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let more = pages.len() > most;
    pages.truncate(most);
    for page in &mut pages {
        page.preview = preview(db, &page.id)?;
    }
    let next = pages
        .last()
        .filter(|_| more)
        .map(|last| cursor(last.updated_at, &last.id));
    Ok(NotePages { pages, next })
}

pub(crate) fn pages<P: Ports<Sqlite>>(db: &Connection, reader: &str, search: &Search) -> Result<NotePages> {
    let kind = search.kind.as_deref().map(|kind| check::kind(Some(kind))).transpose()?;
    let books = search
        .book
        .as_deref()
        .map(|book| same_books::<P>(db, reader, book))
        .transpose()?;
    let words = wanted(search.q.as_deref());
    let rows = (!words.is_empty()).then(|| matching(db, reader, &words)).transpose()?;
    let only = Only {
        books: books.as_deref(),
        kind: kind.as_deref(),
        rows: rows.as_deref(),
        before: search.before.as_deref(),
    };
    let mut found_pages = listed(db, reader, &only, LISTED)?;
    if !words.is_empty() {
        for page in &mut found_pages.pages {
            page.found = found(db, &page.id, &words)?;
        }
    }
    Ok(found_pages)
}

pub(crate) fn count(db: &Connection, reader: &str, books: &[String]) -> Result<i64> {
    Ok(db.query_row_cached(
        "SELECT count(*) FROM notebook_page WHERE principal_id=? AND deleted_at IS NULL
            AND book_id IN (SELECT value FROM json_each(?))",
        [reader, written(books)?.as_str()],
        |r| r.get(0),
    )?)
}

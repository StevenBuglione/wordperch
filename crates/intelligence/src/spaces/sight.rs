use std::collections::BTreeSet;

use rusqlite::{CachedStatement, Connection, OptionalExtension as _, named_params};
use serde_json::json;
use wordperch_intelligence_api::spaces::{Fence, Shut, Sight, Space};
use wordperch_store::{CachedReads as _, Result};

use super::places::fence;

pub(crate) const FENCE: &str = "fence(book,edition,section,spot) AS MATERIALIZED (SELECT value->>'$.book',
    value->>'$.edition', value->>'$.section', value->>'$.offset' FROM json_each(:fences))";

pub(crate) const VISIBLE: &str = "NOT EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='message' AND p.subject_id=m.id
        AND NOT EXISTS (SELECT 1 FROM fence f CROSS JOIN ai_place q ON q.subject='message' AND q.subject_id=m.id
            AND q.edition_id=f.edition WHERE f.book=p.book_id AND (q.section,q.utf16_offset)<=(f.section,f.spot)))
    AND (t.book_id IS NULL OR EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='message' AND p.subject_id=m.id
        AND p.book_id=t.book_id))";

pub(crate) const TITLED: &str = "NOT EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='title' AND p.subject_id=t.id
        AND NOT EXISTS (SELECT 1 FROM fence f CROSS JOIN ai_place q ON q.subject='title' AND q.subject_id=t.id
            AND q.edition_id=f.edition WHERE f.book=p.book_id AND (q.section,q.utf16_offset)<=(f.section,f.spot)))
    AND (t.book_id IS NULL OR EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='title' AND p.subject_id=t.id
        AND p.book_id=t.book_id))";

pub(super) const IN_REACH: &str = "NOT EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='item' AND p.subject_id=k.id
        AND NOT EXISTS (SELECT 1 FROM fence f CROSS JOIN ai_place q ON q.subject='item' AND q.subject_id=k.id
            AND q.edition_id=f.edition WHERE f.book=p.book_id AND (q.section,q.utf16_offset)<=(f.section,f.spot)))
    AND (k.space<>'book' OR EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='item' AND p.subject_id=k.id
        AND p.book_id=k.space_id))";

pub(super) const TELLS_SHUT: &str = "EXISTS (SELECT 1 FROM json_each(:shut) x WHERE
    x.value->>'$.book'=(SELECT s.book_id FROM ai_thread s WHERE s.id=m.thread_id)
    OR EXISTS (SELECT 1 FROM json_each(m.context) c WHERE json_extract(c.value,'$.book')=x.value->>'$.book')
    OR (m.role='assistant' AND m.created_at-coalesce(m.elapsed_ms,0)<=x.value->>'$.since'
        AND EXISTS (SELECT 1 FROM ai_message e JOIN ai_thread o ON o.id=e.thread_id
            WHERE e.principal_id=m.principal_id AND e.created_at<=m.created_at
            AND (o.id=m.thread_id OR o.project_id=(SELECT s.project_id FROM ai_thread s WHERE s.id=m.thread_id))
            AND (o.book_id=x.value->>'$.book' OR EXISTS (SELECT 1 FROM json_each(e.context) c
                WHERE json_extract(c.value,'$.book')=x.value->>'$.book')))))";

pub(crate) const fn inside(space: &Space) -> &'static str {
    match space {
        Space::Book(_) => "t.book_id=:space AND t.project_id IS NULL",
        Space::Project(_) => "t.project_id=:space",
    }
}

pub(crate) fn fences(fences: &[Fence]) -> String {
    let rows: Vec<_> = fences
        .iter()
        .map(|f| json!({"book": f.book, "edition": f.edition, "section": f.section, "offset": f.offset}))
        .collect();
    json!(rows).to_string()
}

pub(super) fn shut(shut: &[Shut]) -> String {
    let rows: Vec<_> = shut.iter().map(|s| json!({"book": s.book, "since": s.since})).collect();
    json!(rows).to_string()
}

pub fn sight<C: crate::Config>(db: &Connection, reader: &str, books: &[String]) -> Result<Sight> {
    let mut fences = Vec::with_capacity(books.len());
    for book in books {
        fences.extend(fence::<C>(db, reader, book)?);
    }
    Ok(Sight {
        fences,
        shut: Vec::new(),
    })
}

fn listed(statement: rusqlite::Result<CachedStatement<'_>>, args: impl rusqlite::Params) -> Result<BTreeSet<String>> {
    Ok(statement?
        .query_map(args, |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn chat_books(db: &Connection, reader: &str) -> Result<Vec<String>> {
    let books = listed(
        db.prepare_cached(
            "SELECT book_id FROM ai_thread WHERE principal_id=?1 AND book_id IS NOT NULL
            UNION SELECT book_id FROM ai_chat_book WHERE principal_id=?1",
        ),
        [reader],
    )?;
    Ok(books.into_iter().collect())
}

pub fn books_of(db: &Connection, reader: &str, space: &Space) -> Result<Vec<String>> {
    let mut books = listed(
        db.prepare_cached(&format!(
            "SELECT x.book_id FROM ai_thread t JOIN ai_chat_book x ON x.thread_id=t.id
                WHERE t.principal_id=:reader AND {inside}
                UNION SELECT t.book_id FROM ai_thread t WHERE t.principal_id=:reader AND {inside} AND t.book_id IS NOT NULL",
            inside = inside(space)
        )),
        named_params! {":reader": reader, ":space": space.id()},
    )?;
    match space {
        Space::Book(book) => {
            books.insert(book.clone());
        }
        Space::Project(id) => books.extend(listed(
            db.prepare_cached("SELECT book_id FROM ai_project_book WHERE principal_id=? AND project_id=?"),
            [reader, id],
        )?),
    }
    Ok(books.into_iter().collect())
}

pub fn books_of_chat(db: &Connection, reader: &str, thread: &str) -> Result<Vec<String>> {
    let books = listed(
        db.prepare_cached(
            "SELECT book_id FROM ai_thread WHERE principal_id=?1 AND id=?2 AND book_id IS NOT NULL
            UNION SELECT book_id FROM ai_chat_book WHERE principal_id=?1 AND thread_id=?2",
        ),
        [reader, thread],
    )?;
    Ok(books.into_iter().collect())
}

pub(crate) fn visible(db: &Connection, message: &str, at: Option<&[Fence]>) -> Result<bool> {
    let Some(at) = at else {
        return Ok(true);
    };
    let found = db
        .query_row_cached(
            &format!(
                "WITH {FENCE} SELECT {VISIBLE} FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id WHERE m.id=:message"
            ),
            named_params! {":message": message, ":fences": fences(at)},
            |r| r.get(0),
        )
        .optional()?;
    Ok(found.unwrap_or(false))
}

pub(super) fn known(db: &Connection, item: &str, at: &[Fence]) -> Result<bool> {
    let found = db
        .query_row_cached(
            &format!("WITH {FENCE} SELECT {IN_REACH} FROM ai_memory k WHERE k.id=:item"),
            named_params! {":item": item, ":fences": fences(at)},
            |r| r.get(0),
        )
        .optional()?;
    Ok(found.unwrap_or(false))
}

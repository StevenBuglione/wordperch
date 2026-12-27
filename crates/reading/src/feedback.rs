mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_library_api::inbox::Post;
use wordperch_library_api::inbox::told::{Matter, Told};
pub use wordperch_reading_api::feedback::{Change, Input, Item, List, Reply};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

pub fn list<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
) -> rusqlite::Result<List> {
    let rows: Vec<Item> = db
        .prepare_cached(
            "SELECT id, reader_name, kind, book_id, body, diagnostics, state, created_at, reply, reply_up_to FROM reader_feedback
             ORDER BY CASE state WHEN 'new' THEN 0 WHEN 'read' THEN 1 ELSE 2 END, created_at DESC LIMIT 200",
        )?
        .query_map([], |r| {
            Ok(Item {
                id: r.get(0)?,
                reader: r.get(1)?,
                kind: r.get(2)?,
                book_id: r.get(3)?,
                book_title: None,
                body: r.get(4)?,
                diagnostics: r.get(5)?,
                state: r.get(6)?,
                created_at: r.get(7)?,
                reply: r.get(8)?,
                reply_up_to: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut items = Vec::with_capacity(rows.len());
    for mut item in rows {
        item.book_title = item.book_id.as_deref().map(|b| L::book_title(db, b)).transpose()?;
        items.push(item);
    }
    Ok(List { items })
}

pub fn unread(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row_cached("SELECT count(*) FROM reader_feedback WHERE state='new'", [], |r| {
        r.get(0)
    })
}

pub fn mark(db: &Connection, id: &str, state: &str, now: i64) -> Result<()> {
    if !["new", "read", "done"].contains(&state) {
        return Err(Error::Failure("invalid_feedback"));
    }
    let changed = db.execute(
        "UPDATE reader_feedback SET state=?, updated_at=? WHERE id=?",
        params![state, now, id],
    )?;
    if changed == 0 {
        return Err(Error::Failure("feedback_not_found"));
    }
    Ok(())
}

pub fn reply<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    id: &str,
    reply: &str,
    up_to: Option<i32>,
    now: i64,
) -> Result<()> {
    let text = utf16::trim(reply);
    if text.is_empty()
        || utf16::utf16_len(text) > 4000
        || text.contains('\0')
        || up_to.is_some_and(|n| !(1..=999).contains(&n))
    {
        return Err(Error::Failure("invalid_feedback"));
    }
    let (principal, book, kind): (String, Option<String>, String) = db
        .query_row_cached(
            "SELECT principal_id, book_id, kind FROM reader_feedback WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::Failure("feedback_not_found"))?;
    db.execute(
        "UPDATE reader_feedback SET reply=?, reply_up_to=?, state=CASE state WHEN 'new' THEN 'read' ELSE state END, updated_at=? WHERE id=?",
        params![text, up_to, now, id],
    )?;
    let about = match (kind.as_str(), &book) {
        ("idea", _) => Matter::Idea,
        ("problem", _) => Matter::Problem,
        (_, Some(book)) => Matter::Book(Some(L::book_title(db, book)?)),
        (_, None) => Matter::Book(None),
    };
    let told = Told::Replied {
        about,
        reply: text.to_owned(),
    };
    let words = told.words(Language::English);
    let source = format!("feedback:{id}");
    L::post_to_inbox(
        db,
        &Post {
            principal: &principal,
            kind: "reply",
            title: &words.title,
            body: &words.body,
            told: Some(&told),
            source: &source,
            book: book.as_deref(),
            spoiler_chapter: up_to.filter(|_| book.is_some()),
        },
        now,
    )
}

pub fn send<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    reader: &str,
    input: &Input,
    now: i64,
) -> Result<Item> {
    let invalid = !["idea", "problem", "book"].contains(&input.kind.as_str())
        || utf16::is_blank(&input.body)
        || utf16::utf16_len(&input.body) > 4000
        || input.diagnostics.as_deref().map_or(0, utf16::utf16_len) > 8000
        || (input.kind == "book" && input.book_id.as_deref().is_none_or(utf16::is_blank))
        || input.body.contains('\0');
    if invalid {
        return Err(Error::Failure("invalid_feedback"));
    }
    let id = wordperch_store::uuid()?;
    let body = utf16::trim(&input.body);
    db.execute(
        "INSERT INTO reader_feedback(id, principal_id, reader_name, kind, book_id, body, diagnostics, created_at) VALUES(?,?,?,?,?,?,?,?)",
        params![id, principal, reader, input.kind, input.book_id, body, input.diagnostics, now],
    )?;
    Ok(Item {
        id,
        reader: reader.to_owned(),
        kind: input.kind.clone(),
        book_id: input.book_id.clone(),
        book_title: input.book_id.as_deref().map(|b| L::book_title(db, b)).transpose()?,
        body: body.to_owned(),
        diagnostics: input.diagnostics.clone(),
        state: "new".to_owned(),
        created_at: now,
        reply: None,
        reply_up_to: None,
    })
}

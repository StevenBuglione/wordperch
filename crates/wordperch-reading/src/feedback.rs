//! What readers send the owner, and the owner's answers (Kotlin `ReaderAccountStore.feedback`, `markFeedback`,
//! `replyFeedback`, `sendFeedback`). The caller checks a reader's access to the book their feedback is about.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_library::catalog::title;
use wordperch_library::inbox::{Post, post};

/// `FeedbackItem`, every field written.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub reader: String,
    pub kind: String,
    pub book_id: Option<String>,
    pub book_title: Option<String>,
    pub body: String,
    pub diagnostics: Option<String>,
    pub state: String,
    pub created_at: i64,
    pub reply: Option<String>,
    pub reply_up_to: Option<i32>,
}

/// `FeedbackList`.
#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub items: Vec<Item>,
}

/// `FeedbackChange`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub state: String,
}

/// `FeedbackReply`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Reply {
    pub body: String,
    #[serde(default)]
    pub up_to_chapter: Option<i32>,
}

/// What readers sent the owner, unread first.
pub fn list(db: &Connection) -> rusqlite::Result<List> {
    let rows: Vec<Item> = db
        .prepare(
            "SELECT id, reader_name, kind, book_id, body, diagnostics, state, created_at, reply, reply_up_to FROM reader_feedback
             ORDER BY CASE state WHEN 'new' THEN 0 WHEN 'read' THEN 1 ELSE 2 END, created_at DESC LIMIT ?",
        )?
        .query_map([200], |r| {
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
        item.book_title = item.book_id.as_deref().map(|b| title(db, b)).transpose()?;
        items.push(item);
    }
    Ok(List { items })
}

/// Marks a reader's feedback new, read or done. Kotlin stamps it with the wall clock, as `now` is here.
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

/// The owner answers what a reader sent. The answer goes to that reader's Inbox, and when it talks about a book up
/// to chapter `up_to`, it waits there until they reach that chapter.
pub fn reply(db: &Connection, id: &str, reply: &str, up_to: Option<i32>, now: i64) -> Result<()> {
    let text = kotlin::trim(reply);
    if text.is_empty()
        || kotlin::utf16_len(text) > 4000
        || text.contains('\0')
        || up_to.is_some_and(|n| !(1..=999).contains(&n))
    {
        return Err(Error::Failure("invalid_feedback"));
    }
    let (principal, book, kind): (String, Option<String>, String) = db
        .query_row(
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
    let what = match kind.as_str() {
        "idea" => "idea".to_owned(),
        "problem" => "problem report".to_owned(),
        _ => format!(
            "report about {}",
            match &book {
                Some(book) => title(db, book)?,
                None => "a book".to_owned(),
            }
        ),
    };
    let source = format!("feedback:{id}");
    post(
        db,
        &Post {
            principal: &principal,
            kind: "reply",
            title: &format!("Your admin replied to your {what}"),
            body: text,
            source: &source,
            book: book.as_deref(),
            spoiler_chapter: up_to.filter(|_| book.is_some()),
        },
        now,
    )
}

/// `FeedbackInput`, read as strictly as Kotlin's `Json` reads it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Input {
    pub kind: String,
    pub body: String,
    #[serde(default)]
    pub book_id: Option<String>,
    #[serde(default)]
    pub diagnostics: Option<String>,
}

/// A reader sends the owner an idea, a problem or a report about a book (`ReaderAccountStore.sendFeedback`), under
/// the name they have now.
pub fn send(db: &Connection, principal: &str, reader: &str, input: &Input, now: i64) -> Result<Item> {
    let invalid = !["idea", "problem", "book"].contains(&input.kind.as_str())
        || kotlin::is_blank(&input.body)
        || kotlin::utf16_len(&input.body) > 4000
        || input.diagnostics.as_deref().map_or(0, kotlin::utf16_len) > 8000
        || (input.kind == "book" && input.book_id.as_deref().is_none_or(kotlin::is_blank))
        || input.body.contains('\0');
    if invalid {
        return Err(Error::Failure("invalid_feedback"));
    }
    let id = wordperch_accounts::uuid()?;
    let body = kotlin::trim(&input.body);
    db.execute(
        "INSERT INTO reader_feedback(id, principal_id, reader_name, kind, book_id, body, diagnostics, created_at) VALUES(?,?,?,?,?,?,?,?)",
        params![id, principal, reader, input.kind, input.book_id, body, input.diagnostics, now],
    )?;
    Ok(Item {
        id,
        reader: reader.to_owned(),
        kind: input.kind.clone(),
        book_id: input.book_id.clone(),
        book_title: input.book_id.as_deref().map(|b| title(db, b)).transpose()?,
        body: body.to_owned(),
        diagnostics: input.diagnostics.clone(),
        state: "new".to_owned(),
        created_at: now,
        reply: None,
        reply_up_to: None,
    })
}

//! Readers' automation events the library raises (Kotlin `automation/Automations.kt` `emit` and `emitToAll`). The
//! Kotlin automations runner delivers them; this only records them.

use rusqlite::{Connection, params};
use wordperch_accounts::{Error, Result};

/// A book a library listed for the first time (`ReaderEvents.BOOK_ADDED`).
pub const BOOK_ADDED: &str = "book.added";
/// A reader completed a chapter (`ReaderEvents.CHAPTER_COMPLETED`).
pub const CHAPTER_COMPLETED: &str = "chapter.completed";

/// Records `kind` about `book` for every reader with an automation that takes it, for events that are no one
/// reader's own. `kind` is never one of the text events, so no reader's privacy setting holds it back.
pub fn emit_to_all(db: &Connection, kind: &str, subject: &str, book: &str, now: i64) -> Result<()> {
    let readers: Vec<String> = db
        .prepare("SELECT DISTINCT principal_id FROM automation WHERE events LIKE ?")?
        .query_map([format!("%\"{kind}\"%")], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for reader in readers {
        emit(db, &reader, kind, subject, book, "{}", now)?;
    }
    Ok(())
}

/// Records that `principal` did `kind` to `book`, once per `subject`, for each of their automations that takes it
/// (`Automations.emit`); `data` is the event's JSON object as Kotlin writes it. Never a text event: those also check
/// the book's privacy, which isn't ported.
pub fn emit(
    db: &Connection,
    principal: &str,
    kind: &str,
    subject: &str,
    book: &str,
    data: &str,
    now: i64,
) -> Result<()> {
    let mut takers = Vec::new();
    let mut rows = db.prepare("SELECT id, events FROM automation WHERE principal_id=?")?;
    for row in rows.query_map([principal], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, events) = row?;
        let parsed: serde_json::Value =
            serde_json::from_str(&events).map_err(|_| Error::Failure("JsonDecodingException"))?;
        let serde_json::Value::Array(events) = parsed else {
            return Err(Error::Failure("IllegalArgumentException"));
        };
        let events = events.iter().map(primitive).collect::<Option<Vec<_>>>();
        if events
            .ok_or(Error::Failure("IllegalArgumentException"))?
            .iter()
            .any(|e| e == kind)
        {
            takers.push(id);
        }
    }
    if takers.is_empty() {
        return Ok(());
    }
    let id = wordperch_accounts::uuid()?;
    let inserted = db.execute(
        "INSERT INTO automation_event(id, principal_id, kind, subject, book_id, data, at) VALUES(?,?,?,?,?,?,?)
         ON CONFLICT(principal_id, kind, subject) DO NOTHING",
        params![
            id,
            principal,
            kind,
            wordperch_domain::kotlin::take(subject, 400),
            book,
            data,
            now
        ],
    )? == 1;
    // An event that already happened is not sent again, even to an automation made since.
    if !inserted {
        return Ok(());
    }
    for automation in takers {
        db.execute(
            "INSERT INTO automation_delivery(automation_id, event_id, state, next_at) VALUES(?,?,'pending',?)
             ON CONFLICT(automation_id, event_id) DO NOTHING",
            params![automation, id, now],
        )?;
    }
    Ok(())
}

/// A JSON primitive's content, as Kotlin's `jsonPrimitive.content` reads it.
fn primitive(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Null => Some("null".into()),
        _ => None,
    }
}

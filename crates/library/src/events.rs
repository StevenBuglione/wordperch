mod service;

use rusqlite::{Connection, params};
pub use wordperch_library_api::events::{BOOK_ADDED, BOOK_FINISHED, CHAPTER_COMPLETED, Event};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

pub const HIGHLIGHT_CREATED: &str = "highlight.created";
pub const NOTE_CREATED: &str = "note.created";
const TEXT_EVENTS: [&str; 2] = [HIGHLIGHT_CREATED, NOTE_CREATED];

pub(crate) fn added<'a>(principal: &'a str, work: &'a str) -> Event<'a> {
    Event {
        principal,
        kind: BOOK_ADDED,
        subject: work,
        book: work,
        data: "{}",
    }
}

pub fn emit_to_all(db: &Connection, kind: &str, subject: &str, book: &str, now: i64) -> Result<()> {
    let readers: Vec<String> = db
        .prepare_cached(
            "SELECT principal_id FROM automation WHERE events LIKE ?1
             UNION SELECT principal_id FROM helper_waits WHERE kind=?2",
        )?
        .query_map([&format!("%\"{kind}\"%"), kind], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for reader in readers {
        emit(
            db,
            Event {
                principal: &reader,
                kind,
                subject,
                book,
                data: "{}",
            },
            now,
        )?;
    }
    Ok(())
}

fn tell_helpers(db: &Connection, event: &Event<'_>, now: i64) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO helper_event(helper_id, principal_id, rule, kind, subject, book_id, at, look_at)
         SELECT helper_id, principal_id, rule, kind, ?3, ?4, ?5, ?5 FROM helper_waits WHERE kind=?1 AND principal_id=?2
         ON CONFLICT(helper_id, rule, kind, subject) DO NOTHING",
    )?
    .execute(params![
        event.kind,
        event.principal,
        wordperch_core::utf16::take(event.subject, 400),
        event.book,
        now
    ])?;
    Ok(())
}

pub fn emit(db: &Connection, event: Event<'_>, now: i64) -> Result<()> {
    tell_helpers(db, &event, now)?;
    let Event {
        principal,
        kind,
        subject,
        book,
        data,
    } = event;
    let mut takers = Vec::new();
    let mut rows = db.prepare_cached("SELECT id, events FROM automation WHERE principal_id=?")?;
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
    if TEXT_EVENTS.contains(&kind) && private_book(db, principal, book)? {
        return Ok(());
    }
    let id = wordperch_store::uuid()?;
    let inserted = db.execute(
        "INSERT INTO automation_event(id, principal_id, kind, subject, book_id, data, at) VALUES(?,?,?,?,?,?,?)
         ON CONFLICT(principal_id, kind, subject) DO NOTHING",
        params![
            id,
            principal,
            kind,
            wordperch_core::utf16::take(subject, 400),
            book,
            data,
            now
        ],
    )? == 1;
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

fn primitive(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Null => Some("null".into()),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => None,
    }
}

pub fn private_book(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM ai_private_book WHERE principal_id=? AND book_id=?)",
        [principal, book],
        |r| r.get(0),
    )
}

pub fn ids_of_book(db: &Connection, book: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached(
        "WITH work(id) AS (SELECT COALESCE((SELECT work_id FROM work_alias WHERE alias=?1), ?1))
         SELECT id FROM work UNION SELECT alias FROM work_alias WHERE work_id=(SELECT id FROM work)",
    )?
    .query_map([book], |r| r.get(0))?
    .collect()
}

pub fn private_books(db: &Connection, principal: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached("SELECT DISTINCT book_id FROM ai_private_book WHERE principal_id=?")?
        .query_map([principal], |r| r.get(0))?
        .collect()
}

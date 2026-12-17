//! A reader's Inbox: posting news to it and marking it read (Kotlin `ReaderAccountStore.postInbox`, `inboxSeen`).

use rusqlite::{Connection, params};
use wordperch_domain::kotlin::take;

/// The preference that holds when the reader last opened their Inbox.
pub const SEEN: &str = "inbox.seenAt";

/// One piece of news for a reader, replacing an earlier one from the same `source`.
#[derive(Debug, Clone, Copy)]
pub struct Post<'a> {
    pub principal: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub source: &'a str,
    pub book: Option<&'a str>,
    pub spoiler_chapter: Option<i32>,
}

/// Puts one item in a reader's Inbox, replacing an earlier one from the same source.
pub fn post(db: &Connection, item: &Post<'_>, now: i64) -> wordperch_accounts::Result<()> {
    db.execute(
        "INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at) VALUES(?,?,?,?,?,?,?,?,?)
         ON CONFLICT(principal_id, source) DO UPDATE SET kind=excluded.kind, title=excluded.title, body=excluded.body,
           book_id=excluded.book_id, spoiler_chapter=excluded.spoiler_chapter, created_at=excluded.created_at",
        params![
            wordperch_accounts::uuid()?,
            item.principal,
            item.kind,
            take(item.title, 200),
            take(item.body, 4000),
            item.source,
            item.book,
            item.spoiler_chapter,
            now
        ],
    )?;
    Ok(())
}

/// Everything in the Inbox up to now is read.
pub fn seen(db: &Connection, principal: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES(?,?,?,?)
         ON CONFLICT(principal_id, name) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![principal, SEEN, now.to_string(), now],
    )?;
    Ok(())
}

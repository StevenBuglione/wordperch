mod service;

use rusqlite::{Connection, params};
use wordperch_core::utf16::take;
pub use wordperch_library_api::inbox::{ACCOUNT_NEW_SECONDS, Post, SEEN, seen_on};

pub fn post(db: &Connection, item: &Post<'_>, now: i64) -> wordperch_store::Result<()> {
    db.execute(
        "INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at) VALUES(?,?,?,?,?,?,?,?,?)
         ON CONFLICT(principal_id, source) DO UPDATE SET kind=excluded.kind, title=excluded.title, body=excluded.body,
           book_id=excluded.book_id, spoiler_chapter=excluded.spoiler_chapter, created_at=excluded.created_at",
        params![
            wordperch_store::uuid()?,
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

pub fn seen(db: &Connection, principal: &str, device: Option<&str>, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM reader_preference WHERE principal_id=? AND name GLOB ?||':*' AND updated_at<?",
        params![principal, SEEN, now - ACCOUNT_NEW_SECONDS],
    )?;
    for name in [Some(SEEN.to_owned()), device.map(seen_on)].into_iter().flatten() {
        db.execute(
            "INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES(?,?,?,?)
             ON CONFLICT(principal_id, name) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
            params![principal, name, now.to_string(), now],
        )?;
    }
    Ok(())
}

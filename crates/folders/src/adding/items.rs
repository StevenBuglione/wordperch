use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_folders_api::adding::{
    Added, Announcement, At, Audience, FILE_LIMIT, FORMATS, OPEN_LIMIT, Part, Reason, State, There,
};
use wordperch_store::{Error, Result, Store};

use super::files::{self, NO_SPACE};
use crate::files::component;

const COLUMNS: &str = "id,key,name,bytes,state,reason,audience,created_at,entry_id,book_id";
const STANDS: &str = "CASE added_book.state
    WHEN 'added' THEN EXISTS (SELECT 1 FROM folder_entry f WHERE f.id=added_book.entry_id AND f.missing_since IS NULL)
    WHEN 'already_there' THEN added_book.entry_id IS NULL OR EXISTS (
        SELECT 1 FROM folder_entry f LEFT JOIN added_library l USING(connection_id)
        WHERE f.id=added_book.entry_id AND f.missing_since IS NULL
          AND (l.connection_id IS NULL OR l.shared=1 OR l.owner_id=added_book.reader_id))
    ELSE 1 END";
const LISTED: usize = 200;
const RECENT: i64 = 30 * 86_400;
pub(super) const UNREADABLE: Error = Error::Internal("an added book is stored in a way this version does not know");
pub(super) const MISSING: Error = Error::Failure("added_book_not_found");
const RESERVE: u64 = 1024 * 1024 * 1024;

fn bytes_kept(count: i64) -> u64 {
    u64::try_from(count).unwrap_or_default()
}

fn row(row: &Row<'_>) -> rusqlite::Result<Result<Added>> {
    let (state, reason, audience): (String, Option<String>, String) = (row.get(4)?, row.get(5)?, row.get(6)?);
    let (Some(state), Some(audience)) = (State::named(&state), Audience::named(&audience)) else {
        return Ok(Err(UNREADABLE));
    };
    Ok(Ok(Added {
        id: row.get(0)?,
        key: row.get(1)?,
        name: row.get(2)?,
        bytes: bytes_kept(row.get(3)?),
        received: 0,
        state,
        reason: reason.as_deref().and_then(Reason::named),
        audience,
        created_at: row.get(7)?,
        entry: row.get(8)?,
        book: row.get(9)?,
    }))
}

fn arrived(at: At<'_>, item: Added) -> Added {
    let received = match item.state {
        State::Uploading => files::received(at.places, &item.id).min(item.bytes),
        State::Checking | State::Added | State::AlreadyThere | State::Failed => item.bytes,
    };
    Added { received, ..item }
}

pub(super) fn item(db: &Connection, at: At<'_>, id: &str) -> Result<Added> {
    let found = db
        .prepare_cached(&format!(
            "SELECT {COLUMNS} FROM added_book WHERE reader_id=? AND id=? AND {STANDS}"
        ))?
        .query_row(params![at.reader, id], row)
        .optional()?
        .ok_or(MISSING)??;
    Ok(arrived(at, found))
}

pub(super) fn items(db: &Connection, at: At<'_>) -> Result<Vec<Added>> {
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM added_book
         WHERE reader_id=?1 AND (state NOT IN ('already_there','failed') OR changed_at>?2) AND {STANDS}
         ORDER BY created_at DESC,rowid DESC LIMIT ?3"
    ))?
    .query_map(
        params![at.reader, at.now - RECENT, i64::try_from(LISTED).unwrap_or(i64::MAX)],
        row,
    )?
    .map(|found| Ok(arrived(at, found??)))
    .collect()
}

fn keyed(db: &Connection, at: At<'_>, key: &str) -> Result<Option<Added>> {
    let found = db
        .prepare_cached(&format!("SELECT {COLUMNS} FROM added_book WHERE reader_id=? AND key=?"))?
        .query_row(params![at.reader, key], row)
        .optional()?
        .transpose()?;
    Ok(found.map(|item| arrived(at, item)))
}

fn still_to_come(db: &Connection, at: At<'_>) -> Result<u64> {
    let open = db
        .prepare_cached("SELECT id,bytes FROM added_book WHERE state='uploading'")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(open.into_iter().fold(0, |total, (id, bytes)| {
        total.saturating_add(bytes_kept(bytes).saturating_sub(files::received(at.places, &id)))
    }))
}

const fn needs(bytes: u64) -> u64 {
    bytes.saturating_mul(2).saturating_add(RESERVE)
}

pub(super) fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn acceptable(file: &Announcement<'_>) -> Result<()> {
    let key = (8..=64).contains(&file.key.len()) && file.key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !key || !component(file.name) || !file.sha256.is_none_or(is_digest) {
        return Err(Error::Failure("invalid_book_file"));
    }
    let known = file
        .name
        .rsplit_once('.')
        .is_some_and(|(_, ending)| FORMATS.iter().any(|format| format.eq_ignore_ascii_case(ending)));
    if !known {
        return Err(Error::Failure("book_unsupported"));
    }
    if file.bytes > FILE_LIMIT {
        return Err(Error::Failure("book_too_large"));
    }
    Ok(())
}

pub(super) fn announce(
    db: &Connection,
    at: At<'_>,
    file: Announcement<'_>,
    there: Option<&There>,
    free: u64,
) -> Result<Added> {
    acceptable(&file)?;
    db.execute(
        &format!("DELETE FROM added_book WHERE reader_id=? AND key=? AND NOT ({STANDS})"),
        [at.reader, file.key],
    )?;
    if let Some(known) = keyed(db, at, file.key)? {
        return Ok(known);
    }
    let (state, reason) = match there {
        Some(_) => (State::AlreadyThere, None),
        None if file.bytes == 0 => (State::Failed, Some(Reason::Empty)),
        None => (State::Uploading, None),
    };
    if state == State::Uploading {
        let open: i64 = db.query_row(
            "SELECT count(*) FROM added_book WHERE reader_id=? AND state='uploading'",
            [at.reader],
            |r| r.get(0),
        )?;
        if usize::try_from(open).unwrap_or(usize::MAX) >= OPEN_LIMIT {
            return Err(Error::Failure("too_many_uploads"));
        }
        if free < needs(still_to_come(db, at)?.saturating_add(file.bytes)) {
            return Err(NO_SPACE);
        }
    }
    let (entry, book) = placed(there);
    let id = wordperch_store::uuid()?;
    db.execute(
        "INSERT INTO added_book(id,reader_id,key,name,bytes,sha256,audience,state,reason,entry_id,book_id,created_at,changed_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12)",
        params![
            id,
            at.reader,
            file.key,
            file.name,
            i64::try_from(file.bytes).unwrap_or(i64::MAX),
            file.sha256,
            file.audience.name(),
            state.name(),
            reason.map(Reason::name),
            entry,
            book,
            at.now
        ],
    )?;
    item(db, at, &id)
}

pub(super) fn placed(there: Option<&There>) -> (Option<&str>, Option<&str>) {
    match there {
        Some(There::Entry(id)) => (Some(id), None),
        Some(There::Book(id)) => (None, Some(id)),
        None => (None, None),
    }
}

pub(super) fn receive(store: &Store, at: At<'_>, id: &str, part: Part<'_>, free: u64) -> Result<Added> {
    let before = store.read(|db| item(db, at, id))?;
    if before.state != State::Uploading || before.received != part.from {
        return Err(Error::Failure("upload_moved"));
    }
    let size = u64::try_from(part.bytes.len()).unwrap_or(u64::MAX);
    let after = part.from.saturating_add(size);
    if after > before.bytes {
        return Err(Error::Failure("invalid_book_file"));
    }
    if free < needs(size) {
        return Err(NO_SPACE);
    }
    files::append(at.places, id, part.from, part.bytes)?;
    let state = if after == before.bytes {
        State::Checking
    } else {
        State::Uploading
    };
    let arrived = store.write(|tx| {
        tx.execute(
            "UPDATE added_book SET state=?,changed_at=? WHERE id=? AND state='uploading'",
            params![state.name(), at.now, id],
        )?;
        item(tx, at, id)
    });
    if matches!(arrived, Err(Error::Failure("added_book_not_found"))) {
        files::discard(at.places, id);
    }
    arrived
}

pub(super) fn waiting(db: &Connection) -> Result<Vec<(String, String)>> {
    Ok(db
        .prepare_cached("SELECT reader_id,id FROM added_book WHERE state='checking' ORDER BY changed_at,rowid")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn fail(db: &Connection, at: At<'_>, id: &str, reason: Reason) -> Result<()> {
    db.execute(
        "UPDATE added_book SET state='failed',reason=?,changed_at=? WHERE id=? AND reader_id=? AND state='checking'",
        params![reason.name(), at.now, id, at.reader],
    )?;
    files::discard(at.places, id);
    Ok(())
}

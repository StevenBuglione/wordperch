use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, params};
use wordperch_folders_api::adding::{At, Forgotten, Places, State};
use wordperch_store::{Error, Result, Store};

use super::items::MISSING;
use super::{details, files, items, library};

const DAY: i64 = 86_400;
const UNFINISHED: i64 = 7 * DAY;
const ENDED: i64 = 30 * DAY;
const STRAY: Duration = Duration::from_hours(24);

pub(super) fn remove(db: &Connection, at: At<'_>, id: &str) -> Result<()> {
    let item = items::item(db, at, id)?;
    if item.state == State::Added {
        let entry = item.entry.ok_or(MISSING)?;
        go_missing(db, &entry, at.now)?;
    }
    db.execute("DELETE FROM added_book WHERE id=? AND reader_id=?", [id, at.reader])?;
    files::discard(at.places, id);
    Ok(())
}

pub(super) fn take_down(db: &Connection, entry: &str, now: i64) -> Result<()> {
    if !go_missing(db, entry, now)? {
        return Err(Error::Failure("book_not_found"));
    }
    db.execute("DELETE FROM added_book WHERE entry_id=? AND state='added'", [entry])?;
    Ok(())
}

fn go_missing(db: &Connection, entry: &str, now: i64) -> Result<bool> {
    db.execute(
        "INSERT INTO added_leftover(sha256,due_at) SELECT digest,?2 FROM folder_entry WHERE id=?1
         ON CONFLICT(sha256) DO UPDATE SET due_at=excluded.due_at",
        params![entry, now],
    )?;
    let gone = db.execute(
        "UPDATE folder_entry SET missing_since=? WHERE id=? AND missing_since IS NULL
         AND connection_id IN (SELECT connection_id FROM added_library)",
        params![now, entry],
    )?;
    Ok(gone == 1)
}

pub(super) fn forget(db: &Connection, reader: &str, now: i64) -> Result<Option<Forgotten>> {
    db.execute("DELETE FROM added_book WHERE reader_id=?", [reader])?;
    let Some(library) = library::library(db, Some(reader))? else {
        return Ok(None);
    };
    db.execute(
        "INSERT INTO added_leftover(sha256,due_at) SELECT DISTINCT digest,?2 FROM folder_entry WHERE connection_id=?1
         ON CONFLICT(sha256) DO UPDATE SET due_at=excluded.due_at",
        params![library, now],
    )?;
    let books = db
        .prepare_cached(
            "SELECT DISTINCT c.work_id FROM library_copy c JOIN folder_entry f ON f.id=c.upstream_chapter
             WHERE c.connection_id='native-folders' AND f.connection_id=?",
        )?
        .query_map([&library], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    details::forget(db, &library)?;
    Ok(Some(Forgotten { library, books }))
}

pub(super) fn kept(db: &Connection) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached(
            "SELECT DISTINCT digest FROM folder_entry JOIN added_library USING(connection_id) WHERE missing_since IS NULL",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn run(store: &Store, places: &Places, now: i64) -> Result<usize> {
    let left = store.write(|tx| -> Result<Vec<String>> {
        let ended = tx
            .prepare_cached(
                "DELETE FROM added_book WHERE (state='uploading' AND changed_at<?1)
                    OR (state IN ('failed','already_there') AND changed_at<?2)
                    OR (state='added' AND NOT EXISTS (SELECT 1 FROM folder_entry f
                        WHERE f.id=added_book.entry_id AND f.missing_since IS NULL)) RETURNING id",
            )?
            .query_map(params![now - UNFINISHED, now - ENDED], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        for id in &ended {
            files::discard(places, id);
        }
        strays(tx, places)?;
        Ok(tx
            .prepare_cached("SELECT sha256 FROM added_leftover WHERE due_at<=? ORDER BY due_at")?
            .query_map([now], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    })?;
    let mut gone = 0;
    for digest in left {
        gone += usize::from(store.write(|tx| let_go(tx, places, &digest, now))?);
    }
    Ok(gone)
}

fn strays(db: &Connection, places: &Places) -> Result<()> {
    let Ok(found) = std::fs::read_dir(&places.adding) else {
        return Ok(());
    };
    let open = db
        .prepare_cached("SELECT id FROM added_book WHERE state IN ('uploading','checking')")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<HashSet<String>>>()?;
    for file in found.flatten() {
        let old = file
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| SystemTime::now().duration_since(at).is_ok_and(|age| age > STRAY));
        if let Some(id) = file.file_name().to_str().filter(|id| old && !open.contains(*id)) {
            files::discard(places, id);
        }
    }
    Ok(())
}

fn let_go(db: &Connection, places: &Places, digest: &str, now: i64) -> Result<bool> {
    let (added, listed): (bool, bool) = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM folder_entry JOIN added_library USING(connection_id)
                    WHERE digest=?1 AND missing_since IS NULL),
                EXISTS(SELECT 1 FROM reading_edition e JOIN catalog_book b ON b.book_id=e.series_id
                    WHERE e.source_sha256=?1)",
        [digest],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if listed && !added {
        return Ok(false);
    }
    db.execute("DELETE FROM added_leftover WHERE sha256=?", [digest])?;
    if added || !items::is_digest(digest) {
        return Ok(false);
    }
    db.execute(
        "UPDATE offline_original SET evicted_at=? WHERE sha256=? AND evicted_at IS NULL",
        params![now, digest],
    )?;
    drop(std::fs::remove_file(files::original(places, digest)));
    Ok(true)
}

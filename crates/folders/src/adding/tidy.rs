use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, params};
use wordperch_folders_api::adding::{At, Clear, Forgotten, Leaving, Places, State};
use wordperch_store::{Error, Result, Sqlite, Store};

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

pub(super) fn run(store: &Store, places: &Places, now: i64, clear: &Clear<'_, Sqlite>) -> Result<usize> {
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
        still_kept(tx, now)?;
        Ok(tx
            .prepare_cached("SELECT sha256 FROM added_leftover WHERE due_at<=? ORDER BY due_at")?
            .query_map([now], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    })?;
    let (mut gone, mut stuck) = (0, None);
    for digest in left {
        match store.write(|tx| let_go(tx, places, &digest, now, clear)) {
            Ok(done) => gone += usize::from(done),
            Err(error) => stuck = Some(error),
        }
    }
    stuck.map_or(Ok(gone), Err)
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

pub(super) fn owe(db: &Connection, digest: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO added_leftover(sha256,due_at) VALUES(?,?) ON CONFLICT(sha256) DO UPDATE SET due_at=excluded.due_at",
        params![digest, now],
    )?;
    Ok(())
}

fn still_kept(db: &Connection, now: i64) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO added_leftover(sha256,due_at)
         SELECT DISTINCT f.digest,?1 FROM folder_entry f JOIN added_library USING(connection_id)
         JOIN offline_original o ON o.sha256=f.digest
         WHERE f.missing_since IS NOT NULL AND o.evicted_at IS NULL",
        [now],
    )?;
    Ok(())
}

const REMOVED: &str = "SELECT c.id,c.work_id FROM library_copy c JOIN folder_entry f ON f.id=c.upstream_chapter
    JOIN added_library a ON a.connection_id=f.connection_id
    WHERE c.connection_id='native-folders' AND f.digest=?1 AND f.missing_since IS NOT NULL";

fn removed_books(db: &Connection, digest: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT DISTINCT r.work_id FROM ({REMOVED}) r
             WHERE NOT EXISTS (SELECT 1 FROM catalog_book b WHERE b.book_id=r.work_id)"
        ))?
        .query_map([digest], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn let_go(db: &Connection, places: &Places, digest: &str, now: i64, clear: &Clear<'_, Sqlite>) -> Result<bool> {
    let (added, listed, elsewhere): (bool, bool, bool) = db.query_row(
        &format!(
            "WITH removed AS ({REMOVED})
             SELECT EXISTS(SELECT 1 FROM folder_entry JOIN added_library USING(connection_id)
                        WHERE digest=?1 AND missing_since IS NULL),
                    EXISTS(SELECT 1 FROM catalog_book b JOIN removed r ON r.id=b.copy_id),
                    EXISTS(SELECT 1 FROM reading_edition e LEFT JOIN work_alias w ON w.alias=e.series_id
                        JOIN catalog_book b ON b.book_id=COALESCE(w.work_id,e.series_id)
                        WHERE e.source_sha256=?1 AND b.book_id NOT IN (SELECT work_id FROM removed))"
        ),
        [digest],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if listed && !added {
        return Ok(false);
    }
    db.execute("DELETE FROM added_leftover WHERE sha256=?", [digest])?;
    if added || !items::is_digest(digest) {
        return Ok(false);
    }
    let books = removed_books(db, digest)?;
    clear(
        db,
        Leaving {
            digest,
            books: &books,
            file: !elsewhere,
        },
    )?;
    if elsewhere {
        return Ok(false);
    }
    db.execute(
        "INSERT INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?1,0,?2,?2)
         ON CONFLICT(sha256) DO UPDATE SET evicted_at=COALESCE(evicted_at,excluded.evicted_at)",
        params![digest, now],
    )?;
    match std::fs::remove_file(files::original(places, digest)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::Internal("the file of a removed book could not be deleted"))
        }
        Ok(()) | Err(_) => Ok(true),
    }
}

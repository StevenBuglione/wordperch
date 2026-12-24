use std::collections::BTreeMap;
use std::fs::File;
use std::sync::Mutex;

use crate::{adding, files, index, metadata};
use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_folders_api::{Job, Report};
use wordperch_store::{Error, Result, Store};

static SCAN: Mutex<()> = Mutex::new(());

type Inventory = BTreeMap<String, String>;

fn snapshot(dir: &File) -> Result<Inventory> {
    let mut inventory = Inventory::new();
    files::walk(dir, "", &mut inventory)?;
    Ok(inventory)
}

fn pending(db: &Connection, id: &str, inventory: &Inventory, report: &mut Report) -> Result<Vec<(String, String)>> {
    let mut queued = db.prepare("SELECT path,stamp,failure IS NOT NULL FROM folder_pending WHERE connection_id=?")?;
    let old = queued
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))
        })?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    let mut query =
        db.prepare("SELECT path,stamp FROM folder_entry WHERE connection_id=? AND missing_since IS NULL")?;
    let current = query
        .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Inventory>>()?;
    let mut insert = db.prepare("INSERT OR REPLACE INTO folder_pending(connection_id,path,stamp) VALUES(?,?,?)")?;
    let mut work = Vec::new();
    for (path, stamp) in inventory {
        if current.get(path) == Some(stamp) {
            report.unchanged += 1;
            continue;
        }
        match old.get(path) {
            Some((prior, true)) if stamp == prior => {
                report.refused += 1;
                continue;
            }
            Some((prior, false)) if stamp == prior => {}
            _ => {
                insert.execute(params![id, path, stamp])?;
            }
        }
        work.push((path.clone(), stamp.clone()));
    }
    for path in old.keys() {
        if !inventory.contains_key(path) || current.get(path) == inventory.get(path) {
            db.execute(
                "DELETE FROM folder_pending WHERE connection_id=? AND path=?",
                params![id, path],
            )?;
        }
    }
    Ok(work)
}

struct Imported<'a> {
    connection: &'a str,
    path: &'a str,
    stamp: &'a str,
    digest: String,
    data: String,
}

fn inspect<'a>(job: Job<'a>, dir: &File, path: &'a str, stamp: &'a str) -> Result<Imported<'a>> {
    let file = files::open(dir, path)?;
    let stat = file.metadata().map_err(|_| files::OFFLINE)?;
    if files::stamp(&stat) != stamp {
        return Err(files::CHANGED);
    }
    if stat.len() == 0 || stat.len() > metadata::MAX {
        return Err(Error::Failure("invalid_library_book"));
    }
    let digest = metadata::hash(&file)?;
    let values = metadata::inspect(&file, path)?;
    let data = serde_json::to_string(&values).map_err(|_| files::INVALID)?;
    if files::stamp(&file.metadata().map_err(|_| files::OFFLINE)?) != stamp {
        return Err(files::CHANGED);
    }
    Ok(Imported {
        connection: job.connection,
        path,
        stamp,
        digest,
        data,
    })
}

fn existing(db: &Connection, book: &Imported<'_>, inventory: &Inventory) -> Result<Option<String>> {
    let id: Option<String> = db
        .query_row(
            "SELECT id FROM folder_entry WHERE connection_id=? AND path=? AND (missing_since IS NULL OR digest=?)
        ORDER BY missing_since IS NOT NULL,changed_at DESC LIMIT 1",
            params![book.connection, book.path, book.digest],
            |r| r.get(0),
        )
        .optional()?;
    if id.is_some() {
        return Ok(id);
    }
    let mut query = db.prepare("SELECT id,path FROM folder_entry WHERE connection_id=? AND digest=?")?;
    let mut rows = query.query(params![book.connection, book.digest])?;
    let mut candidate = None;
    while let Some(row) = rows.next()? {
        if !inventory.contains_key(&row.get::<_, String>(1)?) {
            if candidate.is_some() {
                return Ok(None);
            }
            candidate = Some(row.get(0)?);
        }
    }
    Ok(candidate)
}

fn save(db: &Connection, book: &Imported<'_>, inventory: &Inventory, now: i64) -> Result<()> {
    let id = match existing(db, book, inventory)? {
        Some(value) => value,
        None => wordperch_store::uuid()?,
    };
    db.execute("INSERT INTO folder_entry(id,connection_id,path,stamp,digest,metadata,added_at,changed_at) VALUES(?,?,?,?,?,?,?,?)
        ON CONFLICT(id) DO UPDATE SET path=excluded.path,stamp=excluded.stamp,digest=excluded.digest,metadata=excluded.metadata,
        changed_at=excluded.changed_at,missing_since=NULL",params![id,book.connection,book.path,book.stamp,book.digest,book.data,now,now])?;
    db.execute(
        "DELETE FROM folder_pending WHERE connection_id=? AND path=?",
        params![book.connection, book.path],
    )?;
    Ok(())
}

fn finish(db: &Connection, connection: &str, inventory: &Inventory, now: i64) -> Result<usize> {
    let mut stale = db.prepare("SELECT path FROM folder_entry WHERE connection_id=? AND missing_since IS NULL")?;
    let paths = stale
        .query_map([connection], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut removed = 0;
    for path in paths {
        if !inventory.contains_key(&path) {
            removed += db.execute(
                "UPDATE folder_entry SET missing_since=? WHERE connection_id=? AND path=? AND missing_since IS NULL",
                params![now, connection, path],
            )?;
        }
    }
    db.execute(
        "UPDATE folder_source SET scanned_at=?,failure=NULL WHERE connection_id=?",
        params![now, connection],
    )?;
    Ok(removed)
}

fn batch(store: &Store, job: Job<'_>, budget: usize, now: i64) -> Result<Report> {
    let dir = store.read(|db| index::open(db, job, false))?;
    let initial = files::stamp(&dir.metadata().map_err(|_| files::OFFLINE)?);
    let inventory = snapshot(&dir)?;
    let mut report = Report {
        found: inventory.len(),
        ..Report::default()
    };
    let work = store.write(|db| pending(db, job.connection, &inventory, &mut report))?;
    report.remaining = work.len().saturating_sub(budget);
    for (path, stamp) in work.iter().take(budget) {
        match inspect(job, &dir, path, stamp) {
            Ok(book) => {
                store.write(|db| save(db, &book, &inventory, now))?;
                report.indexed += 1;
            }
            Err(Error::Failure("invalid_library_book")) => {
                store.write(|db|->Result<()>{
                    db.execute("UPDATE folder_pending SET failure='invalid_library_book' WHERE connection_id=? AND path=?",params![job.connection,path])?;
                    db.execute("UPDATE folder_entry SET missing_since=? WHERE connection_id=? AND path=? AND missing_since IS NULL",params![now,job.connection,path])?;
                    Ok(())
                })?;
                report.refused += 1;
            }
            Err(other) => return Err(other),
        }
    }
    if report.remaining == 0 {
        let current = store.read(|db| index::open(db, job, false))?;
        if initial != files::stamp(&current.metadata().map_err(|_| files::OFFLINE)?) {
            return Err(files::CHANGED);
        }
        report.removed = store.write(|db| finish(db, job.connection, &inventory, now))?;
    }
    Ok(report)
}

pub(crate) fn run(store: &Store, job: Job<'_>, budget: usize, now: i64) -> Result<Report> {
    if store.read(|db| adding::is_added(db, job.connection))? {
        return Ok(Report::default());
    }
    let _scan = SCAN.lock().map_err(|_| Error::Failure("scan_unavailable"))?;
    let result = batch(store, job, budget, now);
    if let Err(Error::Failure(reason)) = &result {
        store.write(|db| -> Result<()> {
            db.execute(
                "UPDATE folder_source SET failure=? WHERE connection_id=?",
                params![reason, job.connection],
            )?;
            Ok(())
        })?;
    }
    result
}

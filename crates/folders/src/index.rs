use crate::files::{CHANGED, INVALID, OFFLINE};
use crate::{adding, files, metadata};
use rusqlite::{Connection, OptionalExtension as _, params};
use std::fs::File;
use std::io::Seek as _;
use std::path::Path;
use wordperch_folders_api::{Correction, Entry, Folder, Job, Metadata, NATIVE};
use wordperch_store::{Error, Result};

pub(crate) fn folders(db: &Connection, root: &Path) -> Result<Vec<Folder>> {
    let mut query = db.prepare(
        "SELECT directory,writable,connection_id,failure,scanned_at FROM folder_source
         WHERE connection_id NOT IN (SELECT connection_id FROM added_library) ORDER BY directory",
    )?;
    let mut out = query
        .query_map([], |r| {
            Ok(Folder {
                directory: r.get(0)?,
                writable: r.get(1)?,
                connection: r.get(2)?,
                failure: r.get(3)?,
                scanned_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if let Ok(dir) = files::root(root) {
        for name in files::roots(&dir)? {
            if !out.iter().any(|f| f.directory == name) {
                out.push(Folder {
                    directory: name,
                    writable: false,
                    connection: None,
                    failure: None,
                    scanned_at: None,
                });
            }
        }
    }
    Ok(out)
}

pub(crate) fn connect(db: &Connection, job: Job<'_>, name: &str, writable: bool) -> Result<()> {
    if name == "inbox" {
        return Err(INVALID);
    }
    if writable {
        files::prepare(job.root, name)?;
    }
    let dir = files::directory(&files::root(job.root)?, name)?;
    let identity = files::fingerprint(&dir)?;
    if writable && rustix::fs::access(files::anchored(&dir), rustix::fs::Access::WRITE_OK).is_err() {
        return Err(Error::Failure("library_read_only"));
    }
    remember(db, job.connection, name, writable, &identity)
}

fn remember(db: &Connection, connection: &str, directory: &str, writable: bool, identity: &str) -> Result<()> {
    if db.execute(
        "INSERT OR IGNORE INTO folder_source(connection_id,directory,writable,device) VALUES(?,?,?,?)",
        params![connection, directory, writable, identity],
    )? != 1
    {
        return Err(Error::Failure("library_exists"));
    }
    Ok(())
}

pub(crate) fn adopt(db: &Connection, connection: &str, state: &Path, folder: &Path) -> Result<usize> {
    let (folder, state) = (
        folder.canonicalize().map_err(|_| OFFLINE)?,
        state.canonicalize().map_err(|_| OFFLINE)?,
    );
    if folder.starts_with(&state) || state.starts_with(&folder) {
        return Err(Error::Failure("folder_holds_server"));
    }
    let directory = folder.to_str().ok_or(INVALID)?;
    let dir = files::root(&folder)?;
    let mut books = std::collections::BTreeMap::new();
    files::walk(&dir, "", &mut books)?;
    remember(db, connection, directory, false, &files::fingerprint(&dir)?)?;
    Ok(books.len())
}

fn directory(root: &Path, name: &str) -> Result<File> {
    if name.starts_with('/') {
        files::root(Path::new(name))
    } else {
        files::directory(&files::root(root)?, name)
    }
}

pub(crate) fn open(db: &Connection, job: Job<'_>, write: bool) -> Result<File> {
    let (name, writable, identity): (String, bool, String) = db
        .query_row(
            "SELECT f.directory,f.writable,f.device FROM folder_source f JOIN library_member m USING(connection_id)
         WHERE f.connection_id=? AND m.enabled=1",
            [job.connection],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(OFFLINE)?;
    if write && !writable {
        return Err(Error::Failure("library_read_only"));
    }
    let dir = directory(job.root, &name)?;
    if files::fingerprint(&dir)? != identity {
        return Err(OFFLINE);
    }
    Ok(dir)
}

pub(crate) fn accept(db: &Connection, job: Job<'_>, name: &str, stamp: &str) -> Result<()> {
    let dest = open(db, job, true)?;
    files::accept(job.root, &dest, name, stamp)
}

pub(crate) fn list(db: &Connection, connection: &str) -> Result<Vec<Entry>> {
    let mut query=db.prepare("SELECT f.id,f.path,f.digest,f.metadata,f.correction,f.added_at,f.changed_at,EXISTS(
            SELECT 1 FROM book_edit e WHERE e.connection_id=?2 AND e.book=f.id AND e.field IN ('title','authors','series')) FROM folder_entry f
        JOIN library_member m USING(connection_id) WHERE f.connection_id=?1 AND f.missing_since IS NULL AND m.enabled=1 ORDER BY f.path")?;
    let mut rows = query.query([connection, NATIVE])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut metadata: Metadata = serde_json::from_str(&row.get::<_, String>(3)?).map_err(|_| INVALID)?;
        let kept = row.get::<_, Option<String>>(4)?;
        let corrected = kept.is_some() || row.get(7)?;
        if let Some(text) = kept {
            let edit: Correction = serde_json::from_str(&text).map_err(|_| INVALID)?;
            metadata.title = edit.title;
            metadata.authors = edit.authors;
            metadata.series = edit.series;
        }
        out.push(Entry {
            id: row.get(0)?,
            path: row.get(1)?,
            digest: row.get(2)?,
            metadata,
            corrected,
            added_at: row.get(5)?,
            changed_at: row.get(6)?,
        });
    }
    Ok(out)
}

pub(crate) fn correct(db: &Connection, connection: &str, id: &str, edit: Option<&Correction>, now: i64) -> Result<()> {
    let valid = |field: &String| !field.trim().is_empty() && field.len() <= 512 && !field.chars().any(char::is_control);
    if let Some(m) = edit
        && (!valid(&m.title)
            || m.authors.len() > 16
            || !m.authors.iter().all(valid)
            || !m.series.as_ref().is_none_or(valid))
    {
        return Err(Error::Failure("invalid_metadata"));
    }
    if adding::is_added(db, connection)? {
        return adding::correct(db, connection, id, edit, now);
    }
    let changes = edit.map(serde_json::to_string).transpose().map_err(|_| INVALID)?;
    if db.execute(
        "UPDATE folder_entry SET correction=?,changed_at=? WHERE connection_id=? AND id=? AND missing_since IS NULL",
        params![changes, now, connection, id],
    )? != 1
    {
        return Err(Error::Failure("book_not_found"));
    }
    Ok(())
}

pub(crate) fn content(db: &Connection, job: Job<'_>, id: &str, limit: u64) -> Result<File> {
    let (path, expected, digest): (String, String, String) = db
        .query_row(
            "SELECT path,stamp,digest FROM folder_entry
        WHERE connection_id=? AND id=? AND missing_since IS NULL",
            params![job.connection, id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::Failure("book_not_found"))?;
    let added = adding::is_added(db, job.connection)?;
    let file = if added {
        adding::open(job.originals, &digest)?
    } else {
        files::open(&open(db, job, false)?, &path)?
    };
    let stat = file.metadata().map_err(|_| OFFLINE)?;
    if !added && files::stamp(&stat) != expected {
        return Err(CHANGED);
    }
    if stat.len() > limit.min(metadata::MAX) {
        return Err(Error::Failure("epub_size_limit"));
    }
    let mut temp = tempfile::tempfile().map_err(|_| OFFLINE)?;
    let mut input = std::io::Read::take(file, stat.len());
    let size = std::io::copy(&mut input, &mut temp).map_err(|_| OFFLINE)?;
    temp.rewind().map_err(|_| OFFLINE)?;
    if size != stat.len() || metadata::hash(&temp)? != digest {
        return Err(CHANGED);
    }
    Ok(temp)
}

pub(crate) fn cover(db: &Connection, job: Job<'_>, id: &str) -> Result<Option<(Vec<u8>, String)>> {
    let article: Option<String> = db
        .query_row(
            "SELECT json_extract(metadata,'$.cover') FROM folder_entry
        WHERE connection_id=? AND id=? AND missing_since IS NULL",
            params![job.connection, id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let Some(path) = article else { return Ok(None) };
    let file = content(db, job, id, metadata::MAX)?;
    Ok(wordperch_content::epub::image(&files::anchored(&file), &path))
}

pub(crate) fn sections(db: &Connection) -> Result<Vec<wordperch_library_provider_api::LibrarySection>> {
    let mut query=db.prepare("SELECT m.connection_id,m.name FROM library_member m JOIN folder_source f USING(connection_id)
        WHERE m.enabled=1 AND m.connection_id NOT IN (SELECT connection_id FROM added_library WHERE shared=0) ORDER BY m.position")?;
    Ok(query
        .query_map([], |r| {
            Ok(wordperch_library_provider_api::LibrarySection {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_folders_api::adding::{At, Audience, Library, Listed, Shared, State};
use wordperch_library_provider_api::LibrarySection;
use wordperch_store::{Error, Result, Sqlite};

use super::items::{self, MISSING};

const SHARED_DIRECTORY: &str = ".added";

pub(crate) fn is_added(db: &Connection, connection: &str) -> Result<bool> {
    Ok(db
        .prepare_cached("SELECT EXISTS(SELECT 1 FROM added_library WHERE connection_id=?)")?
        .query_row([connection], |r| r.get(0))?)
}

pub(super) fn library(db: &Connection, owner: Option<&str>) -> Result<Option<String>> {
    Ok(db
        .prepare_cached("SELECT connection_id FROM added_library WHERE (?1 IS NULL AND shared=1) OR owner_id=?1")?
        .query_row([owner], |r| r.get(0))
        .optional()?)
}

pub(super) fn open_library(db: &Connection, connection: &str, owner: Option<&str>) -> Result<()> {
    let directory = owner.map_or_else(
        || SHARED_DIRECTORY.to_owned(),
        |_| format!("{SHARED_DIRECTORY}-{connection}"),
    );
    db.execute(
        "INSERT INTO folder_source(connection_id,directory,writable,device) VALUES(?,?,0,'')",
        params![connection, directory],
    )?;
    db.execute(
        "INSERT INTO added_library(connection_id,owner_id,shared) VALUES(?,?,?)",
        params![connection, owner, owner.is_none()],
    )?;
    Ok(())
}

pub(super) fn own_sections(db: &Connection, reader: &str) -> Result<Vec<LibrarySection>> {
    Ok(db
        .prepare_cached(
            "SELECT m.connection_id,m.name FROM added_library a JOIN library_member m USING(connection_id)
             WHERE a.owner_id=? AND m.enabled=1",
        )?
        .query_map([reader], |r| {
            Ok(LibrarySection {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn there(db: &Connection, sections: &[String], digest: &str) -> Result<Option<String>> {
    let mut find = db.prepare_cached(
        "SELECT f.id FROM folder_entry f JOIN library_member m USING(connection_id)
         WHERE f.connection_id=? AND f.digest=? AND f.missing_since IS NULL AND m.enabled=1 LIMIT 1",
    )?;
    for section in sections {
        if let Some(entry) = find.query_row([section, digest], |r| r.get(0)).optional()? {
            return Ok(Some(entry));
        }
    }
    Ok(None)
}

pub(super) fn listed_since(db: &Connection, since: i64) -> Result<Vec<Listed>> {
    Ok(db
        .prepare_cached(
            "SELECT f.id,a.shared,COALESCE(a.owner_id,(SELECT b.reader_id FROM added_book b
                    WHERE b.entry_id=f.id AND b.state='added' ORDER BY b.created_at LIMIT 1))
             FROM folder_entry f JOIN added_library a USING(connection_id)
             WHERE f.missing_since IS NULL AND f.added_at>=? ORDER BY f.added_at DESC,f.id",
        )?
        .query_map([since], |r| {
            Ok(Listed {
                entry: r.get(0)?,
                audience: if r.get(1)? {
                    Audience::Everyone
                } else {
                    Audience::Private
                },
                reader: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn shared(db: &Connection, entry: &str) -> Result<Option<Shared>> {
    Ok(db
        .prepare_cached(
            "SELECT (SELECT b.reader_id FROM added_book b WHERE b.entry_id=f.id AND b.state='added'
                    ORDER BY b.created_at LIMIT 1),f.added_at
             FROM folder_entry f JOIN added_library a USING(connection_id)
             WHERE f.id=? AND a.shared=1 AND f.missing_since IS NULL",
        )?
        .query_row([entry], |r| {
            Ok(Shared {
                by: r.get(0)?,
                added_at: r.get(1)?,
            })
        })
        .optional()?)
}

pub(super) fn show_to(
    db: &Connection,
    at: At<'_>,
    id: &str,
    audience: Audience,
    library: &Library<'_, Sqlite>,
) -> Result<()> {
    let item = items::item(db, at, id)?;
    match (item.state, item.entry) {
        (State::Uploading | State::Checking, _) => {}
        (State::Added, Some(entry)) => move_to(db, &entry, &library(db, audience)?, at.now)?,
        (State::Added | State::AlreadyThere | State::Failed, _) => return Err(MISSING),
    }
    db.execute(
        "UPDATE added_book SET audience=? WHERE id=? AND reader_id=?",
        params![audience.name(), id, at.reader],
    )?;
    Ok(())
}

fn move_to(db: &Connection, entry: &str, target: &str, now: i64) -> Result<()> {
    let (from, digest): (String, String) = db
        .query_row(
            "SELECT connection_id,digest FROM folder_entry WHERE id=? AND missing_since IS NULL",
            [entry],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(MISSING)?;
    if from == target {
        return Ok(());
    }
    if there(db, &[target.to_owned()], &digest)?.is_some() {
        return Err(Error::Failure("book_already_shared"));
    }
    db.execute(
        "UPDATE folder_entry SET connection_id=?,changed_at=? WHERE id=?",
        params![target, now, entry],
    )?;
    Ok(())
}

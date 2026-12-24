use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_folders_api::Metadata;
use wordperch_folders_api::adding::{Added, At, Check, Reason, State, There};
use wordperch_store::{Error, Result, Sqlite, Store};

use super::files;
use super::{details, items, library, tidy};
use crate::metadata::{self, Refusal};

const TRIES: i64 = 3;

fn reason(refusal: Refusal) -> Reason {
    match refusal {
        Refusal::Unsupported => Reason::Unsupported,
        Refusal::Protected => Reason::Protected,
        Refusal::Damaged => Reason::Damaged,
        Refusal::ChapterTooLong => Reason::ChapterTooLong,
        Refusal::Server => Reason::Server,
    }
}

fn begin(store: &Store, at: At<'_>, id: &str) -> Result<(Added, Option<String>, i64)> {
    store.write(|tx| {
        let item = items::item(tx, at, id)?;
        let complete = files::received(at.places, id) == item.bytes;
        if item.state == State::Checking && !complete {
            tx.execute(
                "UPDATE added_book SET state='uploading',changed_at=? WHERE id=?",
                params![at.now, id],
            )?;
            return Ok((items::item(tx, at, id)?, None, 0));
        }
        let (announced, tries) = tx.query_row(
            "UPDATE added_book SET tries=tries+1 WHERE id=? RETURNING sha256,tries",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((item, announced, tries))
    })
}

fn find(db: &Connection, how: &Check<'_, Sqlite>, digest: &str) -> Result<Option<There>> {
    if let Some(entry) = library::there(db, how.sections, digest)? {
        return Ok(Some(There::Entry(entry)));
    }
    Ok((how.elsewhere)(db, digest)?.map(There::Book))
}

pub(super) fn run(store: &Store, at: At<'_>, id: &str, how: &Check<'_, Sqlite>) -> Result<Added> {
    let (item, announced, tries) = begin(store, at, id)?;
    if item.state != State::Checking {
        return Ok(item);
    }
    let give_up = |reason: Reason| {
        store.write(|tx| {
            items::fail(tx, at, id, reason)?;
            items::item(tx, at, id)
        })
    };
    if tries > TRIES {
        return give_up(Reason::Server);
    }
    let file = files::open(&files::partial(at.places, id))?;
    let digest = metadata::hash(&file)?;
    if announced.is_some_and(|announced| announced != digest) {
        return give_up(Reason::Changed);
    }
    let there = store.read(|db| find(db, how, &digest))?;
    let settled = if there.is_some() {
        store.write(|tx| already(tx, at, id, there.as_ref()))
    } else {
        match metadata::read(&file, &item.name) {
            Err(refusal) => return give_up(reason(refusal)),
            Ok(read) => {
                store.write(|tx| tidy::owe(tx, &digest, at.now))?;
                store.write(|tx| place(tx, at, &item, how, &digest, &read))
            }
        }
    };
    match settled {
        Err(Error::Failure("no_space")) => give_up(Reason::NoSpace),
        Ok(()) => {
            files::discard(at.places, id);
            store.read(|db| items::item(db, at, id))
        }
        Err(error) => Err(error),
    }
}

fn already(db: &Connection, at: At<'_>, id: &str, there: Option<&There>) -> Result<()> {
    let (entry, book) = items::placed(there);
    db.execute(
        "UPDATE added_book SET state='already_there',entry_id=?,book_id=?,changed_at=? WHERE id=? AND state='checking'",
        params![entry, book, at.now, id],
    )?;
    Ok(())
}

fn known_before(db: &Connection, at: At<'_>, target: &str, digest: &str) -> Result<Option<String>> {
    let own = library::library(db, Some(at.reader))?;
    Ok(db
        .query_row(
            "SELECT id FROM folder_entry WHERE digest=?1 AND missing_since IS NOT NULL AND connection_id IN (?2,?3)
             ORDER BY connection_id<>?2,changed_at DESC LIMIT 1",
            params![digest, target, own],
            |r| r.get(0),
        )
        .optional()?)
}

fn place(
    db: &Connection,
    at: At<'_>,
    item: &Added,
    how: &Check<'_, Sqlite>,
    digest: &str,
    read: &Metadata,
) -> Result<()> {
    let audience = items::item(db, at, &item.id)?.audience;
    let target = (how.library)(db, audience)?;
    if let Some(entry) = library::there(db, std::slice::from_ref(&target), digest)? {
        return already(db, at, &item.id, Some(&There::Entry(entry)));
    }
    files::keep(at.places, &item.id, digest)?;
    let entry = match known_before(db, at, &target, digest)? {
        Some(entry) => entry,
        None => wordperch_store::uuid()?,
    };
    db.execute(
        "INSERT INTO folder_entry(id,connection_id,path,stamp,digest,metadata,added_at,changed_at)
         VALUES(?1,?2,?3,'',?4,'{}',?5,?5)
         ON CONFLICT(id) DO UPDATE SET connection_id=excluded.connection_id,path=excluded.path,
            added_at=excluded.added_at,changed_at=excluded.changed_at,missing_since=NULL",
        params![entry, target, format!("{digest}/{}", item.name), digest, at.now],
    )?;
    details::keep_file(db, &entry, digest, read, at.now)?;
    db.execute("DELETE FROM added_leftover WHERE sha256=?", [digest])?;
    db.execute(
        "UPDATE added_book SET state='added',entry_id=?,changed_at=? WHERE id=? AND state='checking'",
        params![entry, at.now, item.id],
    )?;
    Ok(())
}

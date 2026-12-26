mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_library_api::own_covers::{Beneath, OwnCover, Picture, Seen, Target};

use crate::people::FIRST_LIBRARY;
use crate::works::canonical;

fn shown(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Option<OwnCover>> {
    db.prepare_cached(
        "SELECT copy_id,version,owner_id IS NOT NULL,chosen_by FROM (
            SELECT o.copy_id,o.version,o.chosen_by,o.chosen_at,(SELECT p.owner_id FROM private_copy p WHERE p.id=o.copy_id) owner_id
            FROM library_copy c CROSS JOIN own_cover o ON o.copy_id=c.id
            WHERE (c.work_id=?1 OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=?1))
                AND EXISTS(SELECT 1 FROM catalog_book b WHERE b.copy_id=c.id))
         WHERE owner_id IS NULL OR owner_id=?2 ORDER BY owner_id IS NULL,chosen_at DESC,copy_id LIMIT 1",
    )?
    .query_row(params![canonical(db, seen.book)?, seen.principal], |row| {
        Ok(OwnCover {
            copy: row.get(0)?,
            version: row.get(1)?,
            private: row.get(2)?,
            by: row.get(3)?,
        })
    })
    .optional()
}

fn picture(db: &Connection, copy: &str) -> rusqlite::Result<Option<Vec<u8>>> {
    db.prepare_cached("SELECT picture FROM own_cover WHERE copy_id=? AND picture IS NOT NULL")?
        .query_row([copy], |row| row.get(0))
        .optional()
}

fn beneath(db: &Connection, copy: &str) -> rusqlite::Result<Option<Beneath>> {
    db.prepare_cached(
        "SELECT a.connection_id IS NOT NULL,
            CASE WHEN a.connection_id IS NULL THEN COALESCE(k.verdict='none',0)
                ELSE json_extract(f.metadata,'$.cover') IS NULL END, COALESCE(m.name,?2)
         FROM library_copy c LEFT JOIN folder_entry f ON c.connection_id='native-folders' AND f.id=c.upstream_chapter
         LEFT JOIN added_library a ON a.connection_id=f.connection_id
         LEFT JOIN catalog_series s ON s.connection_id=c.connection_id AND s.upstream_id=c.upstream_series
         LEFT JOIN library_member m ON m.connection_id=COALESCE(f.connection_id,CASE WHEN c.connection_id='native-folders' THEN s.library_id END,c.connection_id)
         LEFT JOIN cover_check k ON k.copy_id=c.id WHERE c.id=?1",
    )?
    .query_row([copy, FIRST_LIBRARY], |row| {
        Ok(Beneath {
            added: row.get(0)?,
            bare: row.get(1)?,
            library: row.get(2)?,
        })
    })
    .optional()
}

fn target(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Target> {
    let own: Option<String> = db
        .prepare_cached("SELECT id FROM private_copy WHERE (work_id=?1 OR work_id IN (SELECT alias FROM work_alias WHERE work_id=?1))
             AND owner_id=?2 ORDER BY id=?3 DESC,id LIMIT 1",
        )?
        .query_row(params![canonical(db, seen.book)?, seen.principal, seen.copy], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(Target {
        private: own.is_some(),
        copy: own.unwrap_or_else(|| seen.copy.to_owned()),
    })
}

fn choose(db: &Connection, target: &Target, picture: Option<Picture<'_>>, by: &str, now: i64) -> rusqlite::Result<()> {
    take_back(db, target)?;
    db.execute(
        "INSERT INTO own_cover(copy_id,version,picture,chosen_by,chosen_at) VALUES(?,?,?,?,?)",
        params![
            target.copy,
            picture.map(|picture| picture.version),
            picture.map(|picture| picture.bytes),
            by,
            now
        ],
    )?;
    Ok(())
}

fn take_back(db: &Connection, target: &Target) -> rusqlite::Result<()> {
    if target.private {
        db.execute("DELETE FROM own_cover WHERE copy_id=?", [&target.copy])?;
        return Ok(());
    }
    let work: String = db
        .prepare_cached("SELECT work_id FROM library_copy WHERE id=?")?
        .query_row([&target.copy], |row| row.get(0))?;
    db.execute(
        "DELETE FROM own_cover WHERE copy_id IN (SELECT id FROM library_copy
            WHERE work_id=?1 OR work_id IN (SELECT alias FROM work_alias WHERE work_id=?1))
         AND NOT EXISTS(SELECT 1 FROM private_copy p WHERE p.id=own_cover.copy_id)",
        [canonical(db, &work)?],
    )?;
    Ok(())
}

fn removed(db: &Connection, entry: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM own_cover WHERE copy_id IN
            (SELECT id FROM library_copy WHERE connection_id='native-folders' AND upstream_chapter=?)",
        [entry],
    )?;
    Ok(())
}

fn forget(db: &Connection, principal: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM own_cover WHERE copy_id IN (SELECT id FROM private_copy WHERE owner_id=?)",
        [principal],
    )?;
    db.execute("UPDATE own_cover SET chosen_by=NULL WHERE chosen_by=?", [principal])?;
    Ok(())
}

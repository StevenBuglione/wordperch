mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_library_api::own_covers::{Beneath, OwnCover, Picture, Seen, Target};

use crate::works::canonical;

fn shown(db: &Connection, seen: Seen<'_>) -> rusqlite::Result<Option<OwnCover>> {
    db.prepare_cached(
        "SELECT o.copy_id,o.version,p.id IS NOT NULL,o.chosen_by FROM library_copy c CROSS JOIN own_cover o ON o.copy_id=c.id
         LEFT JOIN private_copy p ON p.id=c.id
         WHERE (c.work_id=?1 OR c.work_id IN (SELECT alias FROM work_alias WHERE work_id=?1)) AND CASE WHEN p.id IS NULL THEN c.id=?2 ELSE p.owner_id=?3 END
         ORDER BY p.id IS NULL,o.chosen_at DESC,o.copy_id LIMIT 1",
    )?
    .query_row(params![canonical(db, seen.book)?, seen.copy, seen.principal], |row| {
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
    db.prepare_cached("SELECT picture FROM own_cover WHERE copy_id=?")?
        .query_row([copy], |row| row.get(0))
        .optional()
}

fn beneath(db: &Connection, copy: &str) -> rusqlite::Result<Option<Beneath>> {
    db.prepare_cached(
        "SELECT a.connection_id IS NOT NULL,
            CASE WHEN a.connection_id IS NULL THEN COALESCE(k.verdict='none',0)
                ELSE json_extract(f.metadata,'$.cover') IS NULL END, m.name
         FROM library_copy c LEFT JOIN folder_entry f ON c.connection_id='native-folders' AND f.id=c.upstream_chapter
         LEFT JOIN added_library a ON a.connection_id=f.connection_id
         LEFT JOIN library_member m ON m.connection_id=COALESCE(f.connection_id,c.connection_id)
         LEFT JOIN cover_check k ON k.copy_id=c.id WHERE c.id=?",
    )?
    .query_row([copy], |row| {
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

fn choose(db: &Connection, copy: &str, picture: Picture<'_>, by: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO own_cover(copy_id,version,picture,chosen_by,chosen_at) VALUES(?,?,?,?,?)
         ON CONFLICT(copy_id) DO UPDATE SET version=excluded.version,picture=excluded.picture,
            chosen_by=excluded.chosen_by,chosen_at=excluded.chosen_at",
        params![copy, picture.version, picture.bytes, by, now],
    )?;
    Ok(())
}

fn take_back(db: &Connection, copy: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM own_cover WHERE copy_id=?", [copy])?;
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

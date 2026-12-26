use rusqlite::{Connection, OptionalExtension as _, params};
use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::hex;
use wordperch_core::names::fold;

use crate::catalog::text::{WHOLE_SERIES, sort_key};
use crate::fitting::NATIVE;

const OURS: &str = "wordperch:";
const NEVER_UNSEEN: i64 = i64::MAX;

struct Changed {
    copy: String,
    named: Option<String>,
    row: i64,
    title: String,
    own: String,
    own_name: String,
    alone: bool,
    library: String,
    now: Option<String>,
    exists: bool,
}

pub(crate) fn is_ours(series: &str) -> bool {
    series.starts_with(OURS)
}

pub(super) fn shown_name(db: &Connection, copy: &str) -> rusqlite::Result<Option<String>> {
    db.prepare_cached(
        "SELECT s.name FROM copy_series p JOIN catalog_series s ON s.connection_id=p.connection_id
            AND s.upstream_id=p.upstream_series WHERE p.copy_id=?",
    )?
    .query_row([copy], |row| row.get(0))
    .optional()
}

pub(super) fn leave(db: &Connection, copy: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM copy_series WHERE copy_id=?", [copy])?;
    db.execute(
        "UPDATE catalog_search SET series=(SELECT s.name FROM catalog_book b JOIN catalog_series s
            ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series WHERE b.copy_id=?1)
         WHERE rowid=(SELECT rowid FROM catalog_book WHERE copy_id=?1)",
        [copy],
    )?;
    Ok(())
}

fn changed(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Changed>> {
    db.prepare_cached(
        "SELECT c.id,o.value->>'$',b.rowid,b.title,b.upstream_series,s.name,b.upstream_chapter=?2,s.library_id,
            p.upstream_series,t.name IS NOT NULL
         FROM own_detail o JOIN library_copy c ON c.id=o.copy_id JOIN catalog_book b ON b.copy_id=c.id
         JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
         LEFT JOIN copy_series p ON p.copy_id=c.id AND p.connection_id=c.connection_id
         LEFT JOIN catalog_series t ON t.connection_id=p.connection_id AND t.upstream_id=p.upstream_series
         WHERE o.field='series' AND c.connection_id=?1 ORDER BY c.id",
    )?
    .query_map([connection, WHOLE_SERIES], |row| {
        Ok(Changed {
            copy: row.get(0)?,
            named: row.get(1)?,
            row: row.get(2)?,
            title: row.get(3)?,
            own: row.get(4)?,
            own_name: row.get(5)?,
            alone: row.get(6)?,
            library: row.get(7)?,
            now: row.get(8)?,
            exists: row.get(9)?,
        })
    })?
    .collect()
}

fn same_name(db: &Connection, connection: &str, book: &Changed, name: &str) -> rusqlite::Result<Option<String>> {
    let wanted = fold(name);
    let mut query = db.prepare_cached(
        "SELECT upstream_id,name FROM catalog_series WHERE connection_id=?1 AND (library_id=?2 OR connection_id<>?3)
         ORDER BY library_id<>?2,book_count DESC,upstream_id",
    )?;
    let mut rows = query.query([connection, &book.library, NATIVE])?;
    while let Some(row) = rows.next()? {
        let id = row.get_ref(0)?.as_str()?;
        if !is_ours(id) && fold(row.get_ref(1)?.as_str()?) == wanted {
            return Ok(Some(id.to_owned()));
        }
    }
    Ok(None)
}

fn ours(db: &Connection, connection: &str, book: &Changed, of: &str, name: &str) -> rusqlite::Result<String> {
    let library = if connection == NATIVE {
        book.library.as_str()
    } else {
        ""
    };
    let digest = Sha256::new()
        .chain_update(library)
        .chain_update([0])
        .chain_update(of)
        .finalize();
    let id = format!("{OURS}{}", hex(digest.get(..12).unwrap_or_default()));
    db.prepare_cached(
        "INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,seen)
         SELECT ?1,?2,library_id,?4,?5,added_at,'',?6 FROM catalog_series WHERE connection_id=?1 AND upstream_id=?3
         ON CONFLICT(connection_id,upstream_id) DO NOTHING",
    )?
    .execute(params![connection, id, book.own, name, sort_key(name), NEVER_UNSEEN])?;
    Ok(id)
}

fn place_of(db: &Connection, connection: &str, book: &Changed) -> rusqlite::Result<Option<String>> {
    let Some(name) = &book.named else {
        let alone = format!("\n{}", book.copy);
        return Ok(if book.alone {
            None
        } else {
            Some(ours(db, connection, book, &alone, &book.title)?)
        });
    };
    if let Some(now) = book.now.as_ref().filter(|now| book.exists && !is_ours(now)) {
        return Ok(Some(now.clone()).filter(|now| *now != book.own));
    }
    if fold(&book.own_name) == fold(name) {
        return Ok(None);
    }
    let known = same_name(db, connection, book, name)?;
    Ok(Some(match known {
        Some(known) => known,
        None => ours(db, connection, book, &fold(name), name)?,
    }))
}

pub(crate) fn settle(db: &Connection, connection: &str) -> rusqlite::Result<()> {
    for book in changed(db, connection)? {
        let place = place_of(db, connection, &book)?;
        if place != book.now {
            db.execute("DELETE FROM copy_series WHERE copy_id=?", [&book.copy])?;
            if let Some(place) = &place {
                db.execute(
                    "INSERT INTO copy_series(copy_id,connection_id,upstream_series,by_person) VALUES(?,?,?,1)",
                    [&book.copy, connection, place],
                )?;
            }
        }
        let shown = match (&place, &book.named) {
            (Some(_), Some(_)) => shown_name(db, &book.copy)?.unwrap_or_default(),
            (_, None) => String::new(),
            (None, Some(_)) => book.own_name,
        };
        db.prepare_cached("UPDATE catalog_search SET series=?1 WHERE rowid=?2 AND series IS NOT ?1")?
            .execute(params![shown, book.row])?;
    }
    Ok(())
}

pub(crate) fn clear(db: &Connection, connection: &str) -> rusqlite::Result<()> {
    db.prepare_cached(
        "DELETE FROM catalog_series WHERE connection_id=?1 AND substr(upstream_id,1,length(?2))=?2
            AND NOT EXISTS (SELECT 1 FROM copy_series p WHERE p.connection_id=catalog_series.connection_id
                AND p.upstream_series=catalog_series.upstream_id)",
    )?
    .execute([connection, OURS])?;
    Ok(())
}

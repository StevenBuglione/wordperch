use rusqlite::{Connection, OptionalExtension as _, Row, params, params_from_iter};
use wordperch_store::{CachedReads as _, Result};
use wordperch_video_api::{File, FilePlace, Kind, Relation, Shown, Subject, Trailer, Viewer, WithTrailer};

use crate::links::works_of;
use crate::shown::{SUITS, asked, text};

const WATCHABLE: &str = "FROM screen_copies c
    JOIN screen_works r ON r.id=c.work
    JOIN video_items f ON f.source=c.source AND f.item=c.item
    JOIN video_items t ON t.source=c.source AND t.parent=c.item AND t.kind='CLIP' AND t.clip='TRAILER'
    JOIN video_versions v ON v.source=t.source AND v.item=t.item
    WHERE EXISTS(SELECT 1 FROM video_access a
            WHERE a.principal_id=?1 AND a.source=t.source AND a.section IN ('', t.section))
        AND t.source IN (SELECT value FROM json_each(?2))
        AND (?3 IS NULL OR ?3 > COALESCE(t.minimum_age, f.minimum_age, CASE WHEN ?4 THEN 0 ELSE 255 END))";

const MOST_BOOKS: u32 = 200;

const BOOKS_OF_LINKED: &str = "found(book, work, relation, own, at) AS (
        SELECT COALESCE(a.work_id, l.book_work), l.work, l.relation, 0, l.decided_at FROM linked l
        LEFT JOIN work_alias a ON a.alias=l.book_work WHERE l.book_work IS NOT NULL
        UNION ALL
        SELECT b.book_id, l.work, l.relation, 1, l.decided_at FROM linked l JOIN catalog_book b
            ON b.connection_id=l.connection_id AND b.upstream_series=l.book_series
        WHERE NOT EXISTS (SELECT 1 FROM shown_series s WHERE s.copy_id=b.copy_id)
        UNION ALL
        SELECT b.book_id, l.work, l.relation, 1, l.decided_at FROM linked l JOIN shown_series s
            ON s.connection_id=l.connection_id AND s.upstream_series=l.book_series
        JOIN catalog_book b ON b.copy_id=s.copy_id)";

fn trailer_row(row: &Row<'_>) -> rusqlite::Result<Trailer> {
    Ok(Trailer {
        source: row.get(0)?,
        item: row.get(1)?,
        file: File {
            version: row.get(2)?,
            place: FilePlace {
                folder: row.get(3)?,
                path: row.get(4)?,
                stamp: row.get(5)?,
            },
        },
    })
}

pub(crate) fn trailer(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Trailer>> {
    let query = format!(
        "SELECT t.source, t.item, v.version, v.folder, v.path, v.stamp {WATCHABLE} AND {SUITS} AND r.id=?6
         ORDER BY t.source, t.title, t.item, v.version LIMIT 1"
    );
    let values = params_from_iter(asked(viewer, [text(work)])?);
    Ok(db.query_row_cached(&query, values, trailer_row).optional()?)
}

fn may_be_named(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<bool> {
    let query = format!("SELECT {SUITS} FROM screen_works r WHERE r.id=?6");
    let values = params_from_iter(asked(viewer, [text(work)])?);
    Ok(db.query_row_cached(&query, values, |row| row.get(0))?)
}

pub(crate) fn films(db: &Connection, viewer: Viewer<'_>, subjects: &[Subject]) -> Result<Vec<Shown>> {
    let mut out: Vec<Shown> = Vec::new();
    for subject in subjects {
        for (_, relation, work) in works_of(db, subject)? {
            if out.iter().any(|shown| shown.work == work.id) || !may_be_named(db, viewer, &work.id)? {
                continue;
            }
            out.push(Shown {
                trailer: trailer(db, viewer, &work.id)?.is_some(),
                work: work.id,
                title: work.title,
                year: work.year,
                series: work.kind == Kind::Series,
                relation,
            });
        }
    }
    Ok(out)
}

pub(crate) fn books(db: &Connection, viewer: Viewer<'_>) -> Result<Vec<WithTrailer>> {
    let mut query = db.prepare_cached(&format!(
        "WITH shown(work) AS MATERIALIZED (SELECT DISTINCT r.id {WATCHABLE} AND {SUITS}),
         linked AS (SELECT * FROM screen_links WHERE state='CONFIRMED' AND work IN (SELECT work FROM shown)),
         {BOOKS_OF_LINKED}
         SELECT DISTINCT book, first_value(work) OVER (PARTITION BY book ORDER BY own, at, work) FROM found ORDER BY 1"
    ))?;
    let rows = query.query_map(params_from_iter(asked(viewer, [])?), |row| {
        Ok(WithTrailer {
            book: row.get(0)?,
            work: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn based_on(db: &Connection, work: &str) -> Result<Vec<(String, Relation)>> {
    let mut query = db.prepare_cached(&format!(
        "WITH linked AS (SELECT * FROM screen_links WHERE state='CONFIRMED' AND work=?1), {BOOKS_OF_LINKED}
         SELECT book, relation, min(own) AS own, min(at) AS at FROM found GROUP BY book ORDER BY own, at, book LIMIT ?2"
    ))?;
    let rows = query.query_map(params![work, MOST_BOOKS], |row| {
        let relation: String = row.get(1)?;
        Ok((row.get(0)?, Relation::named(&relation).unwrap_or(Relation::Adaptation)))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn may_go_on(db: &Connection, viewer: Viewer<'_>, trailer: &Trailer) -> Result<bool> {
    let query =
        format!("SELECT EXISTS(SELECT 1 {WATCHABLE} AND {SUITS} AND t.source=?6 AND t.item=?7 AND v.version=?8)");
    let values = asked(
        viewer,
        [&trailer.source, &trailer.item, &trailer.file.version].map(|one| text(one)),
    )?;
    Ok(db.query_row_cached(&query, params_from_iter(values), |row| row.get(0))?)
}

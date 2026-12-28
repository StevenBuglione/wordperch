use super::{Connection, Error, Result, params};
use rusqlite::OptionalExtension as _;
use wordperch_store::CachedReads as _;

pub(crate) fn canonical(db: &Connection, work: &str) -> rusqlite::Result<String> {
    Ok(db
        .query_row_cached("SELECT work_id FROM work_alias WHERE alias=?", [work], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| work.to_owned()))
}

fn blocked(db: &Connection, a: &str, b: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM work_alias WHERE alias IN (?1,?2))
         OR EXISTS(SELECT 1 FROM work_alias a JOIN library_copy c ON c.work_id=a.alias
           WHERE a.work_id=?1 AND NOT EXISTS(SELECT 1 FROM copy_fit f WHERE f.copy_id=c.id))
         OR EXISTS(SELECT 1 FROM library_copy c JOIN library_connection s ON s.id=c.connection_id
           WHERE c.work_id IN (?1,?2) AND s.generation IS NOT NULL
           AND NOT EXISTS(SELECT 1 FROM library_active_source active WHERE active.connection_id=s.id))",
        params![a, b],
        |r| r.get(0),
    )
}

fn oldest_first(db: &Connection, a: &str, b: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare_cached("SELECT id FROM library_series WHERE id IN (?,?) ORDER BY rowid")?
        .query_map(params![a, b], |r| r.get(0))?
        .collect()
}

pub(super) fn refused(db: &Connection, a: &str, b: &str) -> rusqlite::Result<bool> {
    match oldest_first(db, a, b)?.as_slice() {
        [first, later] => blocked(db, later, first),
        _ => Ok(true),
    }
}

pub(super) fn confirm(db: &Connection, a: &str, b: &str, now: i64) -> Result<()> {
    let works = oldest_first(db, a, b)?;
    let [first, later] = works.as_slice() else {
        return Err(Error::Failure("book_not_found"));
    };
    if blocked(db, later, first)? {
        return Err(Error::Failure("invalid_decision"));
    }
    let valid = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_copy a CROSS JOIN library_copy b
        LEFT JOIN catalog_series sa ON sa.connection_id=a.connection_id AND sa.upstream_id=a.upstream_series
        LEFT JOIN catalog_series sb ON sb.connection_id=b.connection_id AND sb.upstream_id=b.upstream_series
        LEFT JOIN catalog_book fa ON fa.copy_id=a.id LEFT JOIN catalog_book fb ON fb.copy_id=b.id
        WHERE a.work_id=? AND b.work_id=? AND (a.connection_id<>b.connection_id
        OR (a.connection_id='native-folders' AND (sa.library_id<>sb.library_id
            OR COALESCE(fa.recorded,0)<>COALESCE(fb.recorded,0)))))",
        params![first, later],
        |r| r.get::<_, bool>(0),
    )?;
    if !valid {
        return Err(Error::Failure("invalid_decision"));
    }
    combine(db, later, first)?;
    Ok(super::decide(db, a, b, "same", now)?)
}

fn combine(db: &Connection, later: &str, first: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE work_alias SET work_id=?1 WHERE work_id=?2",
        params![first, later],
    )?;
    db.execute(
        "INSERT INTO work_alias(alias,work_id) VALUES(?,?)",
        params![later, first],
    )?;
    db.execute(
        "UPDATE catalog_book SET book_id=? WHERE book_id=?",
        params![first, later],
    )?;
    counted_again(db, first)
}

fn counted_again(db: &Connection, book: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_series SET book_count=(SELECT count(DISTINCT b.book_id) FROM catalog_book b
            WHERE b.connection_id=catalog_series.connection_id AND b.upstream_series=catalog_series.upstream_id)
         WHERE (connection_id,upstream_id) IN (SELECT connection_id,upstream_series FROM catalog_book
            WHERE book_id=? AND recorded=1)",
        [book],
    )?;
    Ok(())
}

pub(super) fn undo(db: &Connection, a: &str, b: &str) -> rusqlite::Result<()> {
    let alias: Option<String> = db
        .query_row_cached(
            "DELETE FROM work_alias WHERE (alias=?1 AND work_id=?2) OR (alias=?2 AND work_id=?1) RETURNING alias",
            params![a, b],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(alias) = alias {
        listed_as_itself(db, &alias)?;
    }
    Ok(())
}

fn listed_as_itself(db: &Connection, work: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_book SET book_id=?1 WHERE copy_id IN (SELECT id FROM library_copy WHERE work_id=?1)",
        [work],
    )?;
    counted_again(db, work)
}

pub(crate) fn private(db: &Connection, work: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM private_copy WHERE work_id=?1
            OR work_id IN (SELECT alias FROM work_alias WHERE work_id=?1))",
        [work],
        |r| r.get(0),
    )
}

fn fitted(db: &Connection, copy: &str) -> rusqlite::Result<bool> {
    db.query_row_cached("SELECT EXISTS(SELECT 1 FROM copy_fit WHERE copy_id=?)", [copy], |r| {
        r.get(0)
    })
}

struct Named {
    work: String,
    belongs_to: Option<String>,
}

impl Named {
    const fn alone(work: String) -> Self {
        Self { work, belongs_to: None }
    }
}

fn named(db: &Connection, copy: &str, digest: &str) -> Result<Named> {
    let (work, source): (String, String) = db.query_row_cached(
        "SELECT work_id,connection_id FROM library_copy WHERE id=?",
        [copy],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let target = canonical(db, &work)?;
    if work != target || work != copy || private(db, &work)? || fitted(db, copy)? {
        return Ok(Named::alone(target));
    }
    let matched = db
        .prepare_cached(
            "SELECT DISTINCT COALESCE(a.work_id,e.series_id) FROM reading_edition e
        LEFT JOIN work_alias a ON a.alias=e.series_id WHERE e.source_sha256=?
        AND NOT EXISTS (SELECT 1 FROM private_copy p WHERE p.work_id=e.series_id) LIMIT 2",
        )?
        .query_map([digest], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let [first] = matched.as_slice() else {
        return Ok(Named::alone(work));
    };
    if *first == work || blocked(db, &work, first)? {
        return Ok(Named::alone(work));
    }
    let same_source = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_copy WHERE work_id=? AND connection_id=?)",
        params![first, source],
        |r| r.get::<_, bool>(0),
    )?;
    if same_source || !crate::copies::unclaimed(db, &work, copy)? {
        return Ok(Named::alone(work));
    }
    Ok(Named {
        belongs_to: Some(first.clone()),
        work,
    })
}

pub(super) fn settled(db: &Connection, copy: &str, digest: &str, edition: &str) -> Result<Option<String>> {
    let named = named(db, copy, digest)?;
    let bound: bool = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_copy_edition WHERE copy_id=? AND edition_id=?)",
        params![copy, edition],
        |r| r.get(0),
    )?;
    Ok((bound && named.belongs_to.is_none()).then_some(named.work))
}

pub(super) fn identify(db: &Connection, copy: &str, digest: &str, now: i64) -> Result<String> {
    let Named { work, belongs_to } = named(db, copy, digest)?;
    let Some(first) = belongs_to else { return Ok(work) };
    combine(db, &work, &first)?;
    db.execute(
        "UPDATE library_copy SET link='hash',linked_at=? WHERE id=?",
        params![now, copy],
    )?;
    Ok(first)
}

pub(super) fn bind(db: &Connection, copy: &str, edition: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO library_copy_edition(copy_id,edition_id) VALUES(?,?) ON CONFLICT(copy_id,edition_id) DO NOTHING",
        params![copy, edition],
    )?;
    Ok(())
}

pub(crate) fn put_together(db: &Connection, later: &str, first: &str) -> rusqlite::Result<bool> {
    if later == first || blocked(db, later, first)? {
        return Ok(false);
    }
    combine(db, later, first)?;
    Ok(true)
}

pub(crate) fn take_apart(db: &Connection, later: &str) -> rusqlite::Result<()> {
    if db.execute("DELETE FROM work_alias WHERE alias=?", [later])? > 0 {
        listed_as_itself(db, later)?;
    }
    Ok(())
}

pub(crate) fn joined_by_others(db: &Connection, work: &str, copy: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM copy_fit WHERE copy_id<>?2 AND json_extract(fitted,'$.edition.id')=?1)",
        [work, copy],
        |r| r.get(0),
    )
}

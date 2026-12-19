use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::Result;

const COLUMNS: &str = "id, work_id, upstream_series, upstream_chapter, connection_id";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub id: String,
    pub work: String,
    pub series: String,
    pub chapter: String,
    pub connection: String,
}

fn one(db: &Connection, sql: &str, args: &[&str]) -> rusqlite::Result<Option<Copy>> {
    db.query_row(sql, rusqlite::params_from_iter(args), |r| {
        Ok(Copy {
            id: r.get(0)?,
            work: r.get(1)?,
            series: r.get(2)?,
            chapter: r.get(3)?,
            connection: r.get(4)?,
        })
    })
    .optional()
}

pub fn of(db: &Connection, connection: &str, work: &str) -> rusqlite::Result<Option<Copy>> {
    one(
        db,
        &format!(
            "SELECT {COLUMNS} FROM library_copy WHERE connection_id=? AND work_id=? ORDER BY missing_since IS NOT NULL, linked_at, id LIMIT 1"
        ),
        &[connection, work],
    )
}

pub fn all(db: &Connection, connection: &str) -> rusqlite::Result<Vec<Copy>> {
    db.prepare(&format!("SELECT {COLUMNS} FROM library_copy WHERE connection_id=?"))?
        .query_map([connection], |r| {
            Ok(Copy {
                id: r.get(0)?,
                work: r.get(1)?,
                series: r.get(2)?,
                chapter: r.get(3)?,
                connection: r.get(4)?,
            })
        })?
        .collect()
}

pub fn at(db: &Connection, connection: &str, series: &str, chapter: &str) -> rusqlite::Result<Option<Copy>> {
    one(
        db,
        &format!(
            "SELECT {COLUMNS} FROM library_copy WHERE connection_id=? AND upstream_series=? AND upstream_chapter=?"
        ),
        &[connection, series, chapter],
    )
}

pub fn first_of(db: &Connection, connection: &str, series: &str) -> rusqlite::Result<Option<Copy>> {
    one(
        db,
        &format!(
            "SELECT {COLUMNS} FROM library_copy WHERE connection_id=? AND upstream_series=? ORDER BY length(upstream_chapter), upstream_chapter LIMIT 1"
        ),
        &[connection, series],
    )
}

pub fn find_or_create(
    db: &Connection,
    connection: &str,
    series: &str,
    chapter: &str,
    now: i64,
    identified: impl FnOnce() -> rusqlite::Result<Option<String>>,
) -> Result<Copy> {
    if let Some(copy) = at(db, connection, series, chapter)? {
        return Ok(copy);
    }
    let id = wordperch_accounts::uuid()?;
    let joined = identified()?;
    if joined.is_none() {
        db.execute("INSERT INTO library_series(id) VALUES(?)", [&id])?;
    }
    db.execute(
        "INSERT OR IGNORE INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
         VALUES(?,?,?,?,?,?,?)",
        params![
            id,
            joined.as_deref().unwrap_or(&id),
            connection,
            series,
            chapter,
            if joined.is_none() { "origin" } else { "identifier" },
            now
        ],
    )?;
    let copy = at(db, connection, series, chapter)?.ok_or(wordperch_accounts::Error::Internal("Check failed."))?;
    if copy.id != id && joined.is_none() {
        db.execute("DELETE FROM library_series WHERE id=?", [&id])?;
    }
    Ok(copy)
}

pub fn join(db: &Connection, copy: &Copy, joined: &str, now: i64) -> rusqlite::Result<bool> {
    let own = ["library_copy", "library_series", "catalog_book"];
    let names = ["book_id", "work_id", "series_id", "work_a", "work_b", "alias"];
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for table in &tables {
        let columns: Vec<String> = db
            .prepare("SELECT name FROM pragma_table_info(?)")?
            .query_map([table], |r| r.get::<_, String>(0))?
            .filter(|c| c.as_ref().map_or(true, |c| names.contains(&c.as_str())))
            .collect::<rusqlite::Result<_>>()?;
        for column in &columns {
            if own.contains(&table.as_str()) && column != "work_id" && column != "book_id" {
                continue;
            }
            let quoted = table.replace('"', "\"\"");
            let used = if table == "library_copy" {
                db.query_row(
                    &format!("SELECT 1 FROM \"{quoted}\" WHERE {column}=? AND id<>? LIMIT 1"),
                    params![copy.work, copy.id],
                    |_| Ok(()),
                )
            } else {
                db.query_row(
                    &format!("SELECT 1 FROM \"{quoted}\" WHERE {column}=? LIMIT 1"),
                    [&copy.work],
                    |_| Ok(()),
                )
            }
            .optional()?
            .is_some();
            if used && table != "catalog_book" {
                return Ok(false);
            }
        }
    }
    db.execute(
        "UPDATE library_copy SET work_id=?, link='identifier', linked_at=? WHERE id=?",
        params![joined, now, copy.id],
    )?;
    db.execute("DELETE FROM library_series WHERE id=?", [&copy.work])?;
    Ok(true)
}

pub fn move_to(db: &Connection, copy: &str, chapter: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE library_copy SET upstream_chapter=? WHERE id=?",
        params![chapter, copy],
    )?;
    Ok(())
}

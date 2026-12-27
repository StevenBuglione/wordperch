use std::collections::HashSet;

use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, Statement, params_from_iter};

use super::WritesError;
use super::query::{columns_of, joined};

struct Added {
    table: &'static str,
    key: &'static [&'static str],
    of: &'static str,
}

const fn added(table: &'static str, key: &'static [&'static str]) -> Added {
    Added { table, key, of: "1" }
}

const OF_AN_ADDED_COPY: &str = "id IN (SELECT c.work_id FROM today.library_copy c WHERE NOT EXISTS (\
     SELECT 1 FROM main.library_copy k WHERE k.id=c.id OR (k.connection_id=c.connection_id AND \
     k.upstream_series=c.upstream_series)))";

const ADDED: [Added; 14] = [
    Added {
        of: OF_AN_ADDED_COPY,
        ..added("library_series", &["id"])
    },
    added("library_copy", &["id"]),
    added("folder_entry", &["id"]),
    added("reading_edition", &["id"]),
    added("reading_resource", &["edition_id", "href"]),
    added("reading_block", &["edition_id", "id"]),
    added("library_copy_edition", &["copy_id", "edition_id"]),
    added("edition_metadata", &["edition_id"]),
    added("work_alias", &["alias"]),
    added("audiobook", &["id"]),
    added("audiobook_recording", &["id"]),
    added("audiobook_file", &["connection_id", "path"]),
    added("audiobook_part", &["recording_id", "part"]),
    added("audiobook_chapter", &["recording_id", "chapter"]),
];

pub(super) fn carry(db: &Connection) -> Result<(), WritesError> {
    let known: HashSet<String> = ids(db.prepare("SELECT id FROM library_series")?)?;
    for part in &ADDED {
        copy(db, part)?;
    }
    let empty: Vec<String> = ids(db.prepare(
        "SELECT id FROM library_series WHERE id NOT IN (SELECT work_id FROM library_copy)
           AND id NOT IN (SELECT series_id FROM reading_edition)",
    )?)?;
    let mut delete = db.prepare("DELETE FROM library_series WHERE id=?")?;
    for series in empty.iter().filter(|id| !known.contains(*id)) {
        delete.execute([series])?;
    }
    Ok(())
}

fn ids<C: FromIterator<String>>(mut statement: Statement<'_>) -> Result<C, WritesError> {
    let found = statement.query_map([], |row| row.get(0))?;
    Ok(found.collect::<rusqlite::Result<C>>()?)
}

fn copy(db: &Connection, part: &Added) -> Result<(), WritesError> {
    let Added { table, key, of } = part;
    let held = columns_of(db, "main", table)?;
    let shared: Vec<String> = columns_of(db, "today", table)?
        .into_iter()
        .filter(|name| held.contains(name))
        .collect();
    if !key.iter().all(|key| shared.iter().any(|name| name == key)) {
        return Ok(());
    }
    let names = shared.join(", ");
    let mut insert = db.prepare(&format!(
        "INSERT OR IGNORE INTO main.{table}({names}) VALUES({})",
        vec!["?"; shared.len()].join(", ")
    ))?;
    let mut select = db.prepare(&format!(
        "SELECT {names} FROM today.{table} t WHERE ({of}) AND NOT EXISTS (SELECT 1 FROM main.{table} s WHERE {})",
        joined(key, " AND ", |c| format!("s.{c} IS t.{c}"))
    ))?;
    let mut rows = select.query([])?;
    while let Some(row) = rows.next()? {
        let values = (0..shared.len())
            .map(|at| row.get::<_, Value>(at))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        match insert.execute(params_from_iter(values)) {
            Err(error) if error.sqlite_error_code() != Some(ErrorCode::ConstraintViolation) => {
                return Err(error.into());
            }
            _ => {}
        }
    }
    Ok(())
}

//! Two servers' databases, compared table by table after the same scenarios.
//!
//! Both started from one consistent snapshot, so any difference in their final rows is a difference in what they
//! wrote. Rows are compared as multisets after the normalisation in [`crate::compare`].

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value};

use crate::client::fnv;
use crate::compare::{Difference, Ids, clip, normalize};

/// Tables that record how the server ran, not what it stored.
const RUNTIME: &[&str] = &["flyway_schema_history", "sqlite_sequence"];

/// Every table's rows as JSON objects, with the column names as keys.
pub type Dump = BTreeMap<String, Vec<Map<String, Value>>>;

/// Every identifier in a dump.
pub fn identifiers<S: std::hash::BuildHasher>(dump: &Dump, out: &mut std::collections::HashSet<String, S>) {
    for row in dump.values().flatten() {
        row.values().for_each(|v| crate::compare::identifiers(v, out));
    }
}

pub fn dump(path: &Path) -> anyhow::Result<BTreeMap<String, Vec<Map<String, Value>>>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let mut tables = BTreeMap::new();
    let names: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for table in names {
        if RUNTIME.contains(&table.as_str()) || is_fts_shadow(&db, &table)? {
            continue;
        }
        let mut statement = db.prepare(&format!("SELECT * FROM \"{}\"", table.replace('"', "\"\"")))?;
        let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
        let rows = statement.query_map([], |row| {
            let mut out = Map::new();
            for (i, column) in columns.iter().enumerate() {
                out.insert(column.clone(), value(row.get_ref(i)?));
            }
            Ok(out)
        })?;
        tables.insert(table, rows.collect::<Result<_, _>>()?);
    }
    Ok(tables)
}

/// FTS5 keeps its index in shadow tables whose bytes depend on insertion history; the virtual table itself is
/// compared through its content instead.
fn is_fts_shadow(db: &Connection, table: &str) -> rusqlite::Result<bool> {
    let suffixes = ["_data", "_idx", "_docsize", "_config", "_content"];
    for suffix in suffixes {
        if let Some(base) = table.strip_suffix(suffix) {
            let virtual_table: i64 = db.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name=?1 AND sql LIKE 'CREATE VIRTUAL TABLE%'",
                [base],
                |r| r.get(0),
            )?;
            if virtual_table > 0 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn value(cell: ValueRef<'_>) -> Value {
    match cell {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => {
            let text = String::from_utf8_lossy(t);
            // JSON stored as text is compared as JSON, so key order and ids inside it normalise too.
            match serde_json::from_str::<Value>(&text) {
                Ok(json @ (Value::Object(_) | Value::Array(_))) => json,
                _ => Value::String(text.into_owned()),
            }
        }
        ValueRef::Blob(b) => Value::String(format!("<blob {} bytes {:016x}>", b.len(), fnv(b))),
    }
}

/// Differences between two dumps, at most `limit` rows reported per table.
pub fn compare(first: &Dump, second: &Dump, ids_a: &mut Ids, ids_b: &mut Ids, limit: usize) -> Vec<Difference> {
    let mut found = Vec::new();
    for table in first
        .keys()
        .chain(second.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let (Some(left), Some(right)) = (first.get(table), second.get(table)) else {
            found.push(Difference {
                scenario: "database".into(),
                what: format!("table {table} exists on one side only"),
            });
            continue;
        };
        let rows = |rows: &[Map<String, Value>], ids: &mut Ids| {
            let mut out: Vec<String> = rows
                .iter()
                .map(|r| {
                    let mut r = r.clone();
                    crate::compare::pdf_row(table, &mut r);
                    normalize(&Value::Object(r), None, ids).to_string()
                })
                .collect();
            out.sort();
            out
        };
        let (left, right) = (rows(left, ids_a), rows(right, ids_b));
        if left == right {
            continue;
        }
        let only = |these: &[String], those: &[String]| -> Vec<String> {
            let mut remaining = those.to_vec();
            these
                .iter()
                .filter(|row| match remaining.iter().position(|other| other == *row) {
                    Some(index) => {
                        remaining.swap_remove(index);
                        false
                    }
                    None => true,
                })
                .cloned()
                .collect()
        };
        for (side, rows) in [("first", only(&left, &right)), ("second", only(&right, &left))] {
            for row in rows.iter().take(limit) {
                found.push(Difference {
                    scenario: "database".into(),
                    what: format!("{table}: only the {side} server has {}", clip(row, 400)),
                });
            }
            if rows.len() > limit {
                found.push(Difference {
                    scenario: "database".into(),
                    what: format!("{table}: {} more rows on the {side}", rows.len() - limit),
                });
            }
        }
    }
    found
}

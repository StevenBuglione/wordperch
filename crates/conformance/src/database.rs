use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value};

use crate::client::fnv;
use crate::compare::{Difference, Ids, clip, normalize, unmatched};

const RUNTIME: &[&str] = &["flyway_schema_history", "sqlite_sequence"];

pub type Dump = BTreeMap<String, Vec<Map<String, Value>>>;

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
            match serde_json::from_str::<Value>(&text) {
                Ok(json @ (Value::Object(_) | Value::Array(_))) => json,
                _ => Value::String(text.into_owned()),
            }
        }
        ValueRef::Blob(b) => Value::String(format!("<blob {} bytes {:016x}>", b.len(), fnv(b))),
    }
}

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
        let marks = (ids_a.mark(), ids_b.mark());
        let before = found.len();
        let forms = [forms(left, &mut ids_a.frozen()), forms(right, &mut ids_b.frozen())];
        let extra = [unmatched(&forms[0], &forms[1]), unmatched(&forms[1], &forms[0])];
        note(table, &forms, &extra, limit, &mut found);
        let kept = [numbered(left, &extra[0], ids_a), numbered(right, &extra[1], ids_b)];
        let other = [unmatched(&kept[0], &kept[1]), unmatched(&kept[1], &kept[0])];
        note(table, &kept, &other, limit, &mut found);
        if found.len() > before {
            ids_a.forget_since(marks.0);
            ids_b.forget_since(marks.1);
        }
    }
    found
}

type Row = Map<String, Value>;

fn forms(rows: &[Row], ids: &mut Ids) -> Vec<String> {
    rows.iter()
        .map(|row| normalize(&Value::Object(row.clone()), None, ids).to_string())
        .collect()
}

fn numbered(rows: &[Row], extra: &[usize], ids: &mut Ids) -> Vec<String> {
    let kept: Vec<Row> = rows
        .iter()
        .enumerate()
        .filter(|(index, _)| !extra.contains(index))
        .map(|(_, row)| row.clone())
        .collect();
    forms(&kept, ids)
}

fn note(table: &str, rows: &[Vec<String>; 2], only: &[Vec<usize>; 2], limit: usize, found: &mut Vec<Difference>) {
    let mut add = |what: String| {
        found.push(Difference {
            scenario: "database".into(),
            what,
        });
    };
    for (side, (rows, only)) in ["first", "second"].into_iter().zip(rows.iter().zip(only)) {
        for row in only.iter().take(limit).filter_map(|index| rows.get(*index)) {
            add(format!("{table}: only the {side} server has {}", clip(row, 400)));
        }
        if only.len() > limit {
            add(format!("{table}: {} more rows on the {side}", only.len() - limit));
        }
    }
}

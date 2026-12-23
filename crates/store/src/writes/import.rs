use std::cmp::Ordering;
use std::fs;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};
use serde_json::Value as Json;

use super::kinds::{KINDS, Kind, thing};
use super::query::{columns_of, joined, single};
use super::{ImportedWrites, Row, WritesError, WritesFile, add, check};
use crate::store::Store;

pub fn import_writes(store: &Store, file: &Path) -> Result<ImportedWrites, WritesError> {
    let size = fs::symlink_metadata(file)
        .ok()
        .filter(fs::Metadata::is_file)
        .map(|m| m.len());
    check(
        size.is_some_and(|size| (1..=512_000_000).contains(&size)),
        "Name the writes file that export-since made.",
    )?;
    let writes: WritesFile = serde_json::from_str(&fs::read_to_string(file)?)?;
    check(
        writes.format == 1,
        format!("This build reads writes format 1, not {}.", writes.format),
    )?;
    store.write(|tx| replay_all(tx, &writes))
}

fn replay_all(db: &Connection, writes: &WritesFile) -> Result<ImportedWrites, WritesError> {
    check(
        single(db, "SELECT id FROM installation")? == writes.installation,
        "These writes come from another installation.",
    )?;
    let mut counts = ImportedWrites::default();
    for kind in &KINDS {
        let Some(changes) = writes.kinds.get(kind.name) else {
            continue;
        };
        let columns = columns_of(db, "main", kind.table)?;
        if columns.is_empty() || !kind.key.iter().all(|key| columns.contains(*key)) {
            let why = format!("{}: this build has nowhere to keep them", kind.name);
            add(&mut counts.skipped, why, changes.changed.len() + changes.removed.len());
            continue;
        }
        let known = |row: &Row| -> Row {
            row.iter()
                .filter(|(name, _)| columns.contains(name.as_str()))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect()
        };
        for row in &changes.changed {
            replay_changed(db, kind, &known(row), &mut counts)?;
        }
        for row in &changes.removed {
            replay_removed(db, kind, &known(row), &mut counts)?;
        }
    }
    Ok(counts)
}

fn replay_changed(db: &Connection, kind: &Kind, values: &Row, counts: &mut ImportedWrites) -> Result<(), WritesError> {
    for &(column, table) in kind.requires() {
        if let Some(value) = values.get(column)
            && !value.is_null()
            && value.as_str() != Some("")
            && !exists(db, table, &["id"], &[value])?
        {
            add(
                &mut counts.skipped,
                format!("{}: its {} is not on this server", kind.name, thing(table)),
                1,
            );
            return Ok(());
        }
    }
    db.execute_batch("SAVEPOINT replay")?;
    match replay(db, kind, values) {
        Ok(outcome) => {
            match outcome {
                Replay::Applied => add(&mut counts.applied, kind.name, 1),
                Replay::KeptNewer => add(&mut counts.kept_newer, kind.name, 1),
                Replay::Same => {}
            }
            db.execute_batch("RELEASE replay")?;
        }
        Err(WritesError::Sqlite(refused)) => {
            db.execute_batch("ROLLBACK TO replay; RELEASE replay")?;
            let why = format!("{}: refused by the database ({})", kind.name, reason(&refused));
            add(&mut counts.skipped, why, 1);
        }
        Err(other) => return Err(other),
    }
    Ok(())
}

fn reason(error: &rusqlite::Error) -> String {
    let message = if let rusqlite::Error::SqliteFailure(_, Some(message)) = error {
        message.clone()
    } else if let rusqlite::Error::SqlInputError { msg, .. } = error {
        msg.clone()
    } else {
        error.to_string()
    };
    message.split(')').next().unwrap_or_default().to_owned()
}

fn replay_removed(db: &Connection, kind: &Kind, values: &Row, counts: &mut ImportedWrites) -> Result<(), WritesError> {
    let names: Vec<&str> = values.keys().map(String::as_str).collect();
    let sql = format!(
        "DELETE FROM {} WHERE {}",
        kind.table,
        joined(&names, " AND ", |c| format!("{c} IS ?"))
    );
    let mut delete = db.prepare(&sql)?;
    let gone = delete.execute(params_from_iter(bound(values.values())?))?;
    if gone > 0 {
        add(&mut counts.removed, kind.name, gone);
    } else if exists(db, kind.table, kind.key, &key_of(kind, values)?)? {
        add(&mut counts.kept_newer, kind.name, 1);
    }
    Ok(())
}

enum Replay {
    Applied,
    KeptNewer,
    Same,
}

fn replay(db: &Connection, kind: &Kind, values: &Row) -> Result<Replay, WritesError> {
    let key = key_of(kind, values)?;
    let order = kind.newer;
    let wanted = if order.is_empty() {
        "1".to_owned()
    } else {
        joined(order, ", ", |c| format!("CAST(coalesce({c}, 0) AS INTEGER)"))
    };
    let matching = joined(kind.key, " AND ", |c| format!("{c} IS ?"));
    let mut query = db.prepare(&format!("SELECT {wanted} FROM {} WHERE {matching}", kind.table))?;
    let mut found = query.query(params_from_iter(bound(key.iter().copied())?))?;
    let existing: Option<Vec<i64>> = match found.next()? {
        Some(row) => Some((0..order.len()).map(|i| row.get(i)).collect::<Result<_, _>>()?),
        None => None,
    };
    let Some(existing) = existing else {
        let names: Vec<&str> = values.keys().map(String::as_str).collect();
        let sql = format!(
            "INSERT INTO {}({}) VALUES({})",
            kind.table,
            names.join(", "),
            vec!["?"; names.len()].join(", ")
        );
        db.prepare(&sql)?.execute(params_from_iter(bound(values.values())?))?;
        return Ok(Replay::Applied);
    };
    if order.is_empty() {
        return Ok(Replay::Same);
    }
    let incoming = order.iter().map(|c| long_or_zero(values.get(*c)));
    match incoming.zip(&existing).map(|(a, b)| a.cmp(b)).find(|o| o.is_ne()) {
        Some(Ordering::Less) => return Ok(Replay::KeptNewer),
        None | Some(Ordering::Equal) => return Ok(Replay::Same),
        Some(Ordering::Greater) => {}
    }
    let updates: Vec<(&str, &Json)> = values
        .iter()
        .filter(|(name, _)| !kind.key.contains(&name.as_str()))
        .map(|(name, value)| (name.as_str(), value))
        .collect();
    let names: Vec<&str> = updates.iter().map(|(name, _)| *name).collect();
    let sql = format!(
        "UPDATE {} SET {} WHERE {matching}",
        kind.table,
        joined(&names, ", ", |c| format!("{c} = ?"))
    );
    let arguments = bound(updates.iter().map(|(_, value)| *value).chain(key.iter().copied()))?;
    db.prepare(&sql)?.execute(params_from_iter(arguments))?;
    Ok(Replay::Applied)
}

fn key_of<'a>(kind: &Kind, values: &'a Row) -> Result<Vec<&'a Json>, WritesError> {
    kind.key
        .iter()
        .map(|name| {
            values
                .get(*name)
                .ok_or_else(|| WritesError::Check(format!("Key {name} is missing in the map.")))
        })
        .collect()
}

fn long_or_zero(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Number(n)) => n.as_i64(),
        Some(Json::String(text)) => text.parse().ok(),
        _ => None,
    }
    .unwrap_or(0)
}

fn exists(db: &Connection, table: &str, columns: &[&str], values: &[&Json]) -> Result<bool, WritesError> {
    let sql = format!(
        "SELECT 1 FROM {table} WHERE {}",
        joined(columns, " AND ", |c| format!("{c} IS ?"))
    );
    let mut query = db.prepare(&sql)?;
    let mut found = query.query(params_from_iter(bound(values.iter().copied())?))?;
    Ok(found.next()?.is_some())
}

fn bound<'a>(values: impl IntoIterator<Item = &'a Json>) -> Result<Vec<Value>, WritesError> {
    values
        .into_iter()
        .map(|value| match value {
            Json::Null => Ok(Value::Null),
            Json::String(text) => Ok(Value::Text(text.clone())),
            Json::Number(n) => match (n.as_i64(), n.as_f64()) {
                (Some(whole), _) => Ok(Value::Integer(whole)),
                (None, Some(decimal)) => Ok(Value::Real(decimal)),
                (None, None) => Err(WritesError::Check(format!(
                    "Unexpected value {value} in the writes file."
                ))),
            },
            other @ (Json::Bool(_) | Json::Array(_) | Json::Object(_)) => Err(WritesError::Check(format!(
                "Unexpected value {other} in the writes file."
            ))),
        })
        .collect()
}

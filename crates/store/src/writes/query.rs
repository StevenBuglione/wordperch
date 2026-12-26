use rusqlite::types::Value;
use rusqlite::{Connection, ToSql};
use serde_json::{Map, Value as Json};

use super::{Row, WritesError};

pub(super) const BYTES: &str = "hex";

pub(super) fn joined<S: AsRef<str>>(columns: &[S], separator: &str, each: impl Fn(&str) -> String) -> String {
    columns
        .iter()
        .map(|c| each(c.as_ref()))
        .collect::<Vec<_>>()
        .join(separator)
}

pub(super) fn rows(db: &Connection, sql: &str, given: &[&dyn ToSql]) -> Result<Vec<Row>, WritesError> {
    let mut statement = db.prepare(sql)?;
    let names: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let mut found = statement.query(given)?;
    let mut rows = Vec::new();
    while let Some(row) = found.next()? {
        let mut object = Map::new();
        for (index, name) in names.iter().enumerate() {
            let value = json(row.get(index)?, name)?;
            object.insert(name.clone(), value);
        }
        rows.push(object);
    }
    Ok(rows)
}

pub(super) fn json(value: Value, name: &str) -> Result<Json, WritesError> {
    Ok(match value {
        Value::Null => Json::Null,
        Value::Integer(n) => n.into(),
        Value::Text(text) => text.into(),
        Value::Real(x) => serde_json::Number::from_f64(x)
            .map(Json::Number)
            .ok_or_else(|| WritesError::Check(format!("Unexpected Double {x} in {name}.")))?,
        Value::Blob(bytes) => serde_json::json!({ BYTES: wordperch_crypto::tokens::to_hex(&bytes) }),
    })
}

pub(super) fn columns_of(db: &Connection, schema: &str, table: &str) -> Result<Vec<String>, WritesError> {
    let mut statement = db.prepare(&format!("PRAGMA {schema}.table_info({table})"))?;
    let names = statement.query_map([], |row| row.get::<_, String>("name"))?;
    Ok(names.collect::<Result<_, _>>()?)
}

pub(super) fn single(db: &Connection, sql: &str) -> Result<String, WritesError> {
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query([])?;
    let value = match rows.next()? {
        Some(row) => row.get::<_, Value>(0)?,
        None => Value::Null,
    };
    match value {
        Value::Integer(n) => Ok(n.to_string()),
        Value::Real(x) => Ok(wordperch_core::java::double_to_string(x)),
        Value::Text(text) => Ok(text),
        Value::Blob(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Value::Null => Err(WritesError::Check(format!("Missing {sql}"))),
    }
}

pub(super) fn schema_of(db: &Connection, schema: &str) -> Result<i32, WritesError> {
    let version = single(
        db,
        &format!(
            "SELECT CAST(version AS INTEGER) FROM {schema}.flyway_schema_history WHERE success=1 ORDER BY installed_rank DESC LIMIT 1"
        ),
    )?;
    version
        .parse()
        .map_err(|_| WritesError::Check(format!("For input string: \"{version}\"")))
}

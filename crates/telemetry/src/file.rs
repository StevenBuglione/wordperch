use std::collections::HashMap;
use std::io::Write;

use rusqlite::{Connection, Row, params};
use serde_json::{Map, Value, json};

use crate::RecordsError;
use crate::records::HOUR;

#[derive(Default)]
struct Aliases(HashMap<String, String>);

impl Aliases {
    fn of(&mut self, kind: &str, id: Option<String>) -> Option<String> {
        let id = id?;
        let next = self.0.len() + 1;
        Some(self.0.entry(id).or_insert_with(|| format!("{kind}-{next}")).clone())
    }
}

fn line(out: &mut dyn Write, value: &Value) -> std::io::Result<()> {
    writeln!(out, "{value}")
}

fn record(row: &Row<'_>, readers: &mut Aliases, devices: &mut Aliases) -> rusqlite::Result<Value> {
    let mut told = Map::new();
    let mut tell = |name: &str, value: Value| {
        if !value.is_null() {
            told.insert(name.to_owned(), value);
        }
    };
    let level: i64 = row.get(0)?;
    tell("level", if level == 0 { "everyday" } else { "development" }.into());
    tell("time_ms", row.get::<_, i64>(1)?.into());
    tell("event", row.get::<_, String>(2)?.into());
    tell("severity", row.get::<_, String>(3)?.into());
    tell("duration_ms", row.get::<_, Option<i64>>(4)?.into());
    tell("trace_id", row.get::<_, Option<String>>(5)?.into());
    tell("span_id", row.get::<_, Option<String>>(6)?.into());
    tell("parent_span_id", row.get::<_, Option<String>>(7)?.into());
    tell("reader", readers.of("reader", row.get(8)?).into());
    tell("device", devices.of("device", row.get(9)?).into());
    let fields: String = row.get(10)?;
    tell("attributes", serde_json::from_str(&fields).unwrap_or(Value::Null));
    Ok(Value::Object(told))
}

pub(crate) fn write(
    db: &Connection,
    version: &str,
    content_of: Option<&str>,
    only: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), RecordsError> {
    line(
        out,
        &json!({
            "format": "wordperch-diagnostics",
            "format_version": 1,
            "server_version": version,
            "made_ms": wordperch_signals::record::now(),
            "holds_reading_content": content_of.is_some(),
        }),
    )?;
    let (mut readers, mut devices) = (Aliases::default(), Aliases::default());
    let mut found = db.prepare(
        "SELECT level, at, kind, severity, took, trace, span, parent, reader, device, fields FROM record
         WHERE (level=0 AND (?1 IS NULL OR reader=?1)) OR (level=1 AND reader=?2) ORDER BY id",
    )?;
    let mut rows = found.query(params![only, content_of])?;
    while let Some(row) = rows.next()? {
        line(out, &record(row, &mut readers, &mut devices)?)?;
    }
    if only.is_some() {
        return Ok(());
    }
    let mut found = db.prepare(
        "SELECT hour, metric, what, result, count, micros, longest, cells FROM timing ORDER BY hour, metric, what, result",
    )?;
    let mut rows = found.query([])?;
    while let Some(row) = rows.next()? {
        line(
            out,
            &json!({
                "metric": row.get::<_, String>(1)?,
                "hour_ms": row.get::<_, i64>(0)?.saturating_mul(HOUR),
                "of": row.get::<_, String>(2)?,
                "result": row.get::<_, String>(3)?,
                "count": row.get::<_, i64>(4)?,
                "sum_us": row.get::<_, i64>(5)?,
                "longest_us": row.get::<_, i64>(6)?,
                "buckets": row.get::<_, String>(7)?,
            }),
        )?;
    }
    let mut found = db.prepare("SELECT hour, name, latest, highest FROM gauge ORDER BY hour, name")?;
    let mut rows = found.query([])?;
    while let Some(row) = rows.next()? {
        line(
            out,
            &json!({
                "metric": row.get::<_, String>(1)?,
                "hour_ms": row.get::<_, i64>(0)?.saturating_mul(HOUR),
                "latest": row.get::<_, i64>(2)?,
                "highest": row.get::<_, i64>(3)?,
            }),
        )?;
    }
    Ok(())
}

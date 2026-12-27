use std::collections::HashMap;
use std::fs;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension as _};

use super::aside::{Aside, take};
use super::export::{Scope, changes, publish, side_by_side};
use super::replay::{Defaults, Replaying, Wins};
use super::{WritesError, WritesSince, books, kinds, query};
use crate::migrate::Migrator;
use crate::snapshot::KEPT_TODAY;
use crate::store::DATABASE_FILE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    pub written: usize,
    pub brought: usize,
    pub left_out: Vec<String>,
}

pub(crate) struct Written<'a> {
    pub(crate) live: &'a Path,
    pub(crate) snapshot: &'a Path,
    pub(crate) scratch: &'a Path,
    pub(crate) file: &'a Path,
    pub(crate) at: &'a dyn Fn() -> String,
}

pub(crate) fn bring_back(written: &Written<'_>, staged: &Path) -> Result<Brought, WritesError> {
    let before = written.scratch.join(DATABASE_FILE);
    fs::create_dir(written.scratch)?;
    fs::copy(written.snapshot, &before)?;
    let snapshot_schema = query::schema_of(&Connection::open(&before)?, "main")?;
    Migrator::new(written.scratch, written.scratch)
        .run()
        .map_err(|error| WritesError::Check(error.to_string()))?;
    let compared = side_by_side(written.live, &before)?;
    let mut since = WritesSince {
        format: 1,
        installation: query::single(&compared, "SELECT id FROM main.installation")?,
        snapshot_schema,
        source_schema: query::schema_of(&compared, "main")?,
        exported_at: (written.at)(),
        kinds: changes(&compared, Scope::Everything)?,
    };
    let aside = take(&compared, &mut since)?;
    Aside::write(aside.as_ref(), written.file)?;
    publish(written.file, &since.to_text())?;
    let defaults = defaults(&compared)?;
    drop(compared);
    let count: usize = since
        .kinds
        .iter()
        .map(|(_, changes)| changes.changed.len() + changes.removed.len())
        .sum();
    let kinds: HashMap<String, _> = since
        .kinds
        .into_iter()
        .map(|(name, changes)| (name.to_owned(), changes))
        .collect();
    let mut db = Connection::open(staged)?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.execute("ATTACH DATABASE ?1 AS today", [written.live.to_string_lossy()])?;
    let tx = db.transaction()?;
    books::carry(&tx)?;
    if let Some(aside) = &aside {
        aside.leave_out(&tx)?;
    }
    let (brought, _) = Replaying::new(&tx, Wins::Incoming)
        .with_defaults(defaults)
        .run(&kinds)?;
    let mut left_out = brought.left_out();
    left_out.extend(aside.as_ref().map(Aside::named));
    left_out.extend(choices_without_a_place(&tx)?);
    left_out.extend(notifications_in_english(&tx)?);
    left_out.extend(not_understood(&tx)?);
    tx.commit()?;
    db.execute_batch("DETACH DATABASE today")?;
    Ok(Brought {
        written: count + aside.as_ref().map_or(0, Aside::count),
        brought: brought.brought(),
        left_out,
    })
}

const ENDED_WITHOUT: &str = "own_ai";
const SPOKEN: (&str, &str) = ("push_device", "language");

fn choices_without_a_place(db: &Connection) -> Result<Vec<String>, WritesError> {
    let mut named = Vec::new();
    for table in KEPT_TODAY {
        let held = query::columns_of(db, "main", table)?;
        let lost: Vec<String> = db
            .prepare("SELECT name, coalesce(dflt_value,'NULL') FROM pragma_table_info(?,'today')")?
            .query_map([table], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
            .filter(|column| {
                !matches!(column, Ok((name, _)) if held.contains(name) || name == ENDED_WITHOUT || (table, name.as_str()) == SPOKEN)
            })
            .map(|column| column.map(|(name, usual)| format!("{name} IS NOT ({usual})")))
            .collect::<Result<_, _>>()?;
        if held.is_empty() || lost.is_empty() {
            continue;
        }
        let sql = format!("SELECT count(*) FROM today.{table} WHERE {}", lost.join(" OR "));
        let count: i64 = db.query_row(&sql, [], |row| row.get(0))?;
        if count > 0 {
            let whose = match table {
                "display_device" => "TVs",
                "push_device" => "devices with notifications",
                "backup_storage" | "backup_storage_former" | "telemetry_collector" => "places backups and reports go",
                "server_alert" | "server_release" | "plugin_block_list" => "notices about this server",
                _ => "sign-ins",
            };
            named.push(format!(
                "{whose}: a choice made for them has no place in this version, so check what they may do ({count})"
            ));
        }
    }
    Ok(named)
}

fn notifications_in_english(db: &Connection) -> Result<Option<String>, WritesError> {
    let (table, language) = SPOKEN;
    let has = |schema| query::columns_of(db, schema, table).map(|held| held.iter().any(|name| name == language));
    if has("main")? || !has("today")? {
        return Ok(None);
    }
    let count: i64 = db.query_row(
        &format!("SELECT count(*) FROM today.{table} WHERE {language}<>'en'"),
        [],
        |row| row.get(0),
    )?;
    Ok((count > 0).then(|| {
        format!(
            "the language of notifications: this version sends them in English. After the next update, close and open the app on these devices to have its language again ({count})"
        )
    }))
}

fn not_understood(db: &Connection) -> Result<Vec<String>, WritesError> {
    if query::columns_of(db, "main", "home_date")?
        .iter()
        .any(|held| held == "yearly")
    {
        return Ok(Vec::new());
    }
    let wordless: i64 = db.query_row("SELECT count(*) FROM today.home_date WHERE words='[]'", [], |row| {
        row.get(0)
    })?;
    let without_holidays: i64 = db.query_row(
        "SELECT count(*) FROM today.home_setting WHERE json_valid(body) AND json_extract(body,'$.holidays')=0",
        [],
        |row| row.get(0),
    )?;
    let named = [
        (
            wordless,
            "dates on the home page: this version shows no books for a date without words",
        ),
        (
            without_holidays,
            "the home page: this version can't leave out holidays, so they show again",
        ),
    ];
    Ok(named
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, why)| format!("{why} ({count})"))
        .collect())
}

pub(super) fn defaults(db: &Connection) -> Result<Defaults, WritesError> {
    let tables =
        kinds::all().flat_map(|kind| std::iter::once(kind.table).chain(kind.parts.iter().map(|part| part.table)));
    let mut all = Defaults::new();
    for table in tables {
        let written: Vec<(String, String)> = db
            .prepare("SELECT name, dflt_value FROM pragma_table_info(?) WHERE dflt_value IS NOT NULL")?
            .query_map([table], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut usual = Vec::new();
        for (name, words) in written {
            let value: Option<Value> = db
                .query_row(&format!("SELECT {words}"), [], |row| row.get(0))
                .optional()?;
            usual.push((name.clone(), query::json(value.unwrap_or(Value::Null), &name)?));
        }
        all.insert(table, usual);
    }
    Ok(all)
}

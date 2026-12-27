use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use rusqlite::Connection;
use serde_json::Value as Json;

use super::export::{add_parts, publish};
use super::kinds::{self, Kind};
use super::query::{columns_of, joined, rows};
use super::replay::key_of;
use super::{Changes, Row, WritesError, WritesSince};

pub(super) const ASIDE: &str = "aside.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    pub under: &'static str,
    pub says: &'static str,
    pub since: i32,
}

pub const HELPER_WORDS: [Word; 2] = [
    Word {
        under: "then",
        says: "write",
        since: 156,
    },
    Word {
        under: "kind",
        says: "lines",
        since: 156,
    },
];

const OF_A_HELPER: [(&str, &str); 3] = [
    ("helper", "id IS ?1"),
    ("helper_run", "helper_id IS ?1"),
    (
        "helper_run_shelf",
        "run_id IN (SELECT id FROM main.helper_run WHERE helper_id IS ?1)",
    ),
];

pub(super) struct Aside {
    helpers: Vec<String>,
    pub(super) writes: WritesSince,
}

impl Word {
    fn is_in(&self, file: &Json) -> bool {
        match file {
            Json::Object(members) => members
                .iter()
                .any(|(name, value)| name == self.under && self.is_said(value) || self.is_in(value)),
            Json::Array(items) => items.iter().any(|item| self.is_in(item)),
            Json::Null | Json::Bool(_) | Json::Number(_) | Json::String(_) => false,
        }
    }

    fn is_said(&self, value: &Json) -> bool {
        match value {
            Json::String(text) => text == self.says,
            Json::Object(members) => members.contains_key(self.says),
            Json::Array(items) => items.iter().any(|item| self.is_said(item)),
            Json::Null | Json::Bool(_) | Json::Number(_) => false,
        }
    }
}

fn first_read_by(file: &str) -> Option<i32> {
    let file: Json = serde_json::from_str(file).ok()?;
    let said = HELPER_WORDS.iter().filter(|word| word.is_in(&file));
    said.map(|word| word.since).max()
}

pub(super) fn take(live: &Connection, since: &mut WritesSince) -> Result<Option<Aside>, WritesError> {
    let mut helpers: Vec<String> = Vec::new();
    let mut needs = since.snapshot_schema;
    if !columns_of(live, "main", "helper")?.is_empty() {
        let mut query = live.prepare("SELECT id, file FROM main.helper ORDER BY id")?;
        let mut found = query.query([])?;
        while let Some(row) = found.next()? {
            let first = first_read_by(&row.get::<_, String>(1)?);
            if let Some(first) = first.filter(|first| *first > since.snapshot_schema) {
                needs = needs.max(first);
                helpers.push(row.get(0)?);
            }
        }
    }
    if helpers.is_empty() {
        return Ok(None);
    }
    let mut kept = Vec::new();
    for (table, of) in OF_A_HELPER {
        let Some(kind) = kinds::all().find(|kind| kind.table == table) else {
            continue;
        };
        let mut changed = Vec::new();
        for helper in &helpers {
            changed.extend(whole(live, kind, of, helper)?);
        }
        forget(since, kind, &changed)?;
        kept.push((
            kind.name,
            Changes {
                changed,
                removed: Vec::new(),
            },
        ));
    }
    Ok(Some(Aside {
        helpers,
        writes: WritesSince {
            source_schema: needs,
            kinds: kept,
            ..since.clone()
        },
    }))
}

fn whole(live: &Connection, kind: &Kind, of: &str, helper: &str) -> Result<Vec<Row>, WritesError> {
    let columns = kind.carried(&columns_of(live, "main", kind.table)?);
    let sql = format!(
        "SELECT {} FROM main.{} WHERE {of} ORDER BY {}",
        joined(&columns, ", ", str::to_owned),
        kind.table,
        joined(kind.key, ", ", str::to_owned)
    );
    let mut found = rows(live, &sql, &[&helper])?;
    for row in &mut found {
        add_parts(live, kind, row)?;
    }
    Ok(found)
}

fn forget(since: &mut WritesSince, kind: &Kind, taken: &[Row]) -> Result<(), WritesError> {
    let Some((_, changes)) = since.kinds.iter_mut().find(|(name, _)| *name == kind.name) else {
        return Ok(());
    };
    let taken = taken
        .iter()
        .map(|row| key_of(kind.key, row))
        .collect::<Result<Vec<_>, _>>()?;
    let mut left = Vec::new();
    for row in std::mem::take(&mut changes.changed) {
        if !taken.contains(&key_of(kind.key, &row)?) {
            left.push(row);
        }
    }
    changes.changed = left;
    Ok(())
}

impl Aside {
    pub(super) fn write(aside: Option<&Self>, writes: &Path) -> Result<(), WritesError> {
        let file = writes.with_file_name(ASIDE);
        if let Some(aside) = aside {
            return publish(&file, &aside.writes.to_text());
        }
        match fs::remove_file(&file) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            Ok(()) | Err(_) => Ok(()),
        }
    }

    pub(super) fn leave_out(&self, older: &Connection) -> Result<(), WritesError> {
        if columns_of(older, "main", "helper")?.is_empty() {
            return Ok(());
        }
        let mut delete = older.prepare("DELETE FROM main.helper WHERE id=?")?;
        for helper in &self.helpers {
            delete.execute([helper])?;
        }
        Ok(())
    }

    pub(super) fn count(&self) -> usize {
        self.writes.kinds.iter().map(|(_, changes)| changes.changed.len()).sum()
    }

    pub(super) fn named(&self) -> String {
        format!(
            "helpers: this version doesn't know what they do, so they come back with the next update ({})",
            self.helpers.len()
        )
    }
}

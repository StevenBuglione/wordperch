mod again;
mod aside;
mod back;
mod books;
mod export;
mod import;
mod kinds;
mod query;
mod replay;

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Map, Value as Json};

use crate::error::StoreError;
use crate::snapshot::SnapshotError;

pub use again::{Returned, return_left_out};
pub use aside::{HELPER_WORDS, Word};
pub use back::Brought;
pub(crate) use back::{Written, bring_back};
pub use export::export_since;
pub use import::import_writes;

pub type Row = Map<String, Json>;

#[derive(Debug, Clone, PartialEq)]
pub struct WritesSince {
    pub format: i32,
    pub installation: String,
    pub snapshot_schema: i32,
    pub source_schema: i32,
    pub exported_at: String,
    pub kinds: Vec<(&'static str, Changes)>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    #[serde(default)]
    pub changed: Vec<Row>,
    #[serde(default)]
    pub removed: Vec<Row>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportedWrites {
    pub applied: Counts,
    pub kept_newer: Counts,
    pub removed: Counts,
    pub skipped: Counts,
    pub partly: Counts,
    pub out_of_sight: Counts,
    pub replaced: Option<PathBuf>,
}

pub type Counts = Vec<(String, usize)>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WritesFile {
    format: i32,
    installation: String,
    snapshot_schema: i32,
    source_schema: i32,
    exported_at: String,
    kinds: HashMap<String, Changes>,
}

#[derive(Debug, thiserror::Error)]
pub enum WritesError {
    #[error("{0}")]
    Check(String),
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
    #[error("{0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
}

fn check(ok: bool, message: impl Into<String>) -> Result<(), WritesError> {
    if ok {
        Ok(())
    } else {
        Err(WritesError::Check(message.into()))
    }
}

impl WritesSince {
    pub fn kind(&self, name: &str) -> Option<&Changes> {
        self.kinds
            .iter()
            .find(|(kind, _)| *kind == name)
            .map(|(_, changes)| changes)
    }

    pub fn summary(&self) -> String {
        let kinds: Map<String, Json> = self
            .kinds
            .iter()
            .map(|(name, changes)| {
                let counts = serde_json::json!({"changed": changes.changed.len(), "removed": changes.removed.len()});
                ((*name).to_owned(), counts)
            })
            .collect();
        Json::Object(kinds).to_string()
    }

    pub fn to_text(&self) -> String {
        let kinds: Map<String, Json> = self
            .kinds
            .iter()
            .map(|(name, changes)| ((*name).to_owned(), lists(changes)))
            .collect();
        let mut file = Map::new();
        file.insert("format".into(), self.format.into());
        file.insert("installation".into(), self.installation.clone().into());
        file.insert("snapshotSchema".into(), self.snapshot_schema.into());
        file.insert("sourceSchema".into(), self.source_schema.into());
        file.insert("exportedAt".into(), self.exported_at.clone().into());
        file.insert("kinds".into(), Json::Object(kinds));
        let mut text = String::new();
        pretty(&mut text, &Json::Object(file), 0);
        text.push('\n');
        text
    }
}

impl ImportedWrites {
    pub fn to_json(&self) -> String {
        let counts = |list: &Counts| -> Json {
            Json::Object(
                list.iter()
                    .map(|(name, count)| (name.clone(), (*count).into()))
                    .collect(),
            )
        };
        let mut json = serde_json::json!({
            "applied": counts(&self.applied),
            "keptNewer": counts(&self.kept_newer),
            "removed": counts(&self.removed),
            "skipped": counts(&self.skipped),
        });
        if let Some(json) = json.as_object_mut()
            && !self.partly.is_empty()
        {
            json.insert("partly".to_owned(), counts(&self.partly));
        }
        if let Some(json) = json.as_object_mut()
            && let Some(file) = &self.replaced
        {
            json.insert("replaced".to_owned(), file.display().to_string().into());
        }
        json.to_string()
    }

    pub fn brought(&self) -> usize {
        self.applied.iter().chain(&self.removed).map(|(_, count)| count).sum()
    }

    pub fn left_out(&self) -> Vec<String> {
        let partly = self
            .partly
            .iter()
            .map(|(name, count)| format!("{name}: a part of them has no place in this version ({count})"));
        self.skipped
            .iter()
            .map(|(why, count)| format!("{why} ({count})"))
            .chain(partly)
            .collect()
    }
}

fn lists(changes: &Changes) -> Json {
    let mut lists = Map::new();
    for (list, rows) in [("changed", &changes.changed), ("removed", &changes.removed)] {
        if !rows.is_empty() {
            lists.insert(list.to_owned(), rows.iter().cloned().map(Json::Object).collect());
        }
    }
    Json::Object(lists)
}

fn add(counts: &mut Counts, name: impl Into<String>, count: usize) {
    if count == 0 {
        return;
    }
    let name = name.into();
    match counts.iter_mut().find(|(known, _)| *known == name) {
        Some((_, total)) => *total += count,
        None => counts.push((name, count)),
    }
}

fn pretty(out: &mut String, value: &Json, depth: usize) {
    let (open, close, items): (char, char, Vec<(Option<&String>, &Json)>) = match value {
        Json::Object(map) if !map.is_empty() => ('{', '}', map.iter().map(|(k, v)| (Some(k), v)).collect()),
        Json::Array(list) if !list.is_empty() => ('[', ']', list.iter().map(|v| (None, v)).collect()),
        Json::Object(_) => return out.push_str("{}"),
        Json::Array(_) => return out.push_str("[]"),
        Json::Number(n) if n.is_f64() => {
            return out.push_str(&wordperch_core::java::double_to_string(n.as_f64().unwrap_or_default()));
        }
        scalar @ (Json::Null | Json::Bool(_) | Json::Number(_) | Json::String(_)) => {
            return out.push_str(&scalar.to_string());
        }
    };
    out.push(open);
    for (index, (key, item)) in items.into_iter().enumerate() {
        out.push_str(if index == 0 { "\n" } else { ",\n" });
        out.push_str(&"    ".repeat(depth + 1));
        if let Some(key) = key {
            out.push_str(&Json::String(key.clone()).to_string());
            out.push_str(": ");
        }
        pretty(out, item, depth + 1);
    }
    out.push('\n');
    out.push_str(&"    ".repeat(depth));
    out.push(close);
}

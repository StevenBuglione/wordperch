//! The owner's decisions about each plugin and each plugin's storage, in the tables Kotlin's `SqlitePluginStateStore`
//! writes (`V30__plugins.sql`): the same rows, so either server reads what the other wrote and no migration is needed.
//!
//! `granted_json` is a sorted JSON array; `settings_json` a JSON object in the order the values were saved.

use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};
use wordperch_store::{Store, StoreError};

/// One plugin's `plugin_installation` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub enabled: bool,
    pub granted: BTreeSet<String>,
    /// In saved order, without empty values.
    pub settings: Vec<(String, String)>,
}

impl Record {
    /// A record for a plugin the owner has not decided anything about.
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            enabled: false,
            granted: BTreeSet::new(),
            settings: Vec::new(),
        }
    }

    /// The saved value of `key`, if any.
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value.as_str())
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
}

/// The `granted_json` text: the permissions sorted, as Kotlin's `granted.sorted()` writes them.
pub fn granted_json(granted: &BTreeSet<String>) -> String {
    serde_json::to_string(granted).unwrap_or_else(|_| "[]".into())
}

/// The `settings_json` text, in the order given.
pub fn settings_json(settings: &[(String, String)]) -> String {
    let object: Map<String, Value> = settings
        .iter()
        .map(|(key, value)| (key.clone(), Value::String(value.clone())))
        .collect();
    Value::Object(object).to_string()
}

fn from_sql(error: rusqlite::Error) -> StoreError {
    StoreError::Sqlite(error)
}

/// The record for `id`, if the owner ever decided anything about it. Rows Kotlin can't read are treated as absent.
pub fn record(store: &Store, id: &str) -> Result<Option<Record>, StoreError> {
    let row = store.read(|db| {
        db.query_row(
            "SELECT enabled, granted_json, settings_json FROM plugin_installation WHERE id = ?",
            [id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(from_sql)
    })?;
    Ok(row.and_then(|(enabled, granted, settings)| {
        let granted: BTreeSet<String> = serde_json::from_str(&granted).ok()?;
        let settings: Map<String, Value> = serde_json::from_str(&settings).ok()?;
        let settings = settings
            .into_iter()
            .map(|(key, value)| value.as_str().map(|value| (key, value.to_owned())))
            .collect::<Option<Vec<_>>>()?;
        Some(Record {
            id: id.to_owned(),
            enabled: enabled == 1,
            granted,
            settings,
        })
    }))
}

/// Inserts or replaces the record.
pub fn save(store: &Store, record: &Record) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "INSERT INTO plugin_installation(id, enabled, granted_json, settings_json, updated_at) VALUES (?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET enabled = excluded.enabled, granted_json = excluded.granted_json,
             settings_json = excluded.settings_json, updated_at = excluded.updated_at",
            params![
                record.id,
                i64::from(record.enabled),
                granted_json(&record.granted),
                settings_json(&record.settings),
                now()
            ],
        )
        .map(|_| ())
        .map_err(from_sql)
    })
}

/// Removes the record and all the plugin's storage.
pub fn delete(store: &Store, id: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute("DELETE FROM plugin_installation WHERE id = ?", [id])
            .map_err(from_sql)?;
        db.execute("DELETE FROM plugin_storage WHERE plugin_id = ?", [id])
            .map_err(from_sql)?;
        Ok(())
    })
}

/// A stored value.
pub fn get(store: &Store, plugin: &str, key: &str) -> Result<Option<String>, StoreError> {
    store.read(|db| {
        db.query_row(
            "SELECT value FROM plugin_storage WHERE plugin_id = ? AND key = ?",
            [plugin, key],
            |row| row.get(0),
        )
        .optional()
        .map_err(from_sql)
    })
}

/// Stores a value, replacing any.
pub fn put(store: &Store, plugin: &str, key: &str, value: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "INSERT INTO plugin_storage(plugin_id, key, value, updated_at) VALUES (?,?,?,?)
             ON CONFLICT(plugin_id, key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![plugin, key, value, now()],
        )
        .map(|_| ())
        .map_err(from_sql)
    })
}

/// Removes a value.
pub fn remove(store: &Store, plugin: &str, key: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "DELETE FROM plugin_storage WHERE plugin_id = ? AND key = ?",
            [plugin, key],
        )
        .map(|_| ())
        .map_err(from_sql)
    })
}

/// The keys that start with `prefix`, in order.
pub fn keys(store: &Store, plugin: &str, prefix: &str) -> Result<Vec<String>, StoreError> {
    store.read(|db| {
        let mut statement = db
            .prepare("SELECT key FROM plugin_storage WHERE plugin_id = ? AND substr(key, 1, ?) = ? ORDER BY key")
            .map_err(from_sql)?;
        let length = i64::try_from(prefix.chars().count()).unwrap_or(i64::MAX);
        let rows = statement
            .query_map(params![plugin, length, prefix], |row| row.get(0))
            .map_err(from_sql)?;
        rows.collect::<Result<Vec<String>, _>>().map_err(from_sql)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_written_as_kotlin_writes_them() {
        let vectors: Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/plugins/wire.json"
            ))
            .unwrap_or_default(),
        )
        .unwrap_or(Value::Null);
        let granted = vectors["grantedJson"].as_array().cloned().unwrap_or_default();
        assert_ne!(granted.len(), 0);
        for case in granted {
            let set: BTreeSet<String> = serde_json::from_value(case["granted"].clone()).unwrap_or_default();
            assert_eq!(granted_json(&set), case["json"].as_str().unwrap_or_default());
        }
        let settings = vectors["settingsJson"].as_array().cloned().unwrap_or_default();
        assert_ne!(settings.len(), 0);
        for case in settings {
            let pairs: Vec<(String, String)> = serde_json::from_value(case["settings"].clone()).unwrap_or_default();
            assert_eq!(settings_json(&pairs), case["json"].as_str().unwrap_or_default());
        }
    }
}

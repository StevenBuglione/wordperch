use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};
use wordperch_store::{CachedReads as _, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub enabled: bool,
    pub granted: BTreeSet<String>,
    pub settings: Vec<(String, String)>,
    pub reviewed: Option<String>,
}

impl Record {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            enabled: false,
            granted: BTreeSet::new(),
            settings: Vec::new(),
            reviewed: None,
        }
    }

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

pub(crate) const PIN: &str = "providerDigest";

pub fn granted_json(granted: &BTreeSet<String>) -> String {
    serde_json::to_string(granted).unwrap_or_else(|_| "[]".into())
}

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

pub fn record(store: &Store, id: &str) -> Result<Option<Record>, StoreError> {
    let row = store.read(|db| {
        db.query_row_cached(
            "SELECT enabled, granted_json, settings_json, reviewed_sha256 FROM plugin_installation WHERE id = ?",
            [id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(from_sql)
    })?;
    Ok(row.and_then(|(enabled, granted, settings, reviewed)| {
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
            reviewed,
        })
    }))
}

pub fn save(store: &Store, record: &Record) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "INSERT INTO plugin_installation(id, enabled, granted_json, settings_json, updated_at, reviewed_sha256)
             VALUES (?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET enabled = excluded.enabled, granted_json = excluded.granted_json,
             settings_json = excluded.settings_json, updated_at = excluded.updated_at,
             reviewed_sha256 = excluded.reviewed_sha256",
            params![
                record.id,
                i64::from(record.enabled),
                granted_json(&record.granted),
                settings_json(&record.settings),
                now(),
                record.reviewed
            ],
        )
        .map(|_| ())
        .map_err(from_sql)
    })
}

pub fn delete(store: &Store, id: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute("DELETE FROM plugin_installation WHERE id = ?", [id])
            .map_err(from_sql)?;
        db.execute("DELETE FROM plugin_storage WHERE plugin_id = ?", [id])
            .and_then(|_| db.execute("DELETE FROM plugin_record WHERE plugin_id = ?", [id]))
            .and_then(|_| db.execute("DELETE FROM plugin_folder WHERE plugin_id = ?", [id]))
            .map(|_| ())
            .map_err(from_sql)
    })
}

pub(crate) fn keeps(store: &Store, id: &str) -> Result<bool, StoreError> {
    let set = record(store, id)?.is_some_and(|record| record.settings.iter().any(|(key, _)| key != PIN));
    if set {
        return Ok(true);
    }
    store.read(|db| {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM plugin_storage WHERE plugin_id = ?1)
                 OR EXISTS(SELECT 1 FROM plugin_record WHERE plugin_id = ?1)
                 OR EXISTS(SELECT 1 FROM plugin_folder WHERE plugin_id = ?1)",
            [id],
            |row| row.get(0),
        )
        .map_err(from_sql)
    })
}

pub(crate) fn turned_on(store: &Store) -> Result<Vec<String>, StoreError> {
    store.read(|db| {
        let mut statement = db
            .prepare("SELECT id FROM plugin_installation WHERE enabled = 1 ORDER BY id")
            .map_err(from_sql)?;
        let rows = statement.query_map([], |row| row.get(0)).map_err(from_sql)?;
        rows.collect::<Result<Vec<String>, _>>().map_err(from_sql)
    })
}

pub(crate) fn turn_off(store: &Store, id: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute("UPDATE plugin_installation SET enabled = 0 WHERE id = ?", [id])
            .map_err(from_sql)?;
        Ok(())
    })
}

pub(crate) fn forget(store: &Store, id: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute("DELETE FROM plugin_installation WHERE id = ?", [id])
            .map_err(from_sql)?;
        Ok(())
    })
}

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
    fn rows_are_written_as_the_vectors_record_them() {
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

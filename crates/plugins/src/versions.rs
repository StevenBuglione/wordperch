use std::collections::BTreeSet;

use wordperch_contract::types::{PluginChangeHow, PluginUpdateKind};
use wordperch_store::rusqlite::{self, Connection, OptionalExtension as _, params};
use wordperch_store::{Store, StoreError};

pub const AUTOMATIC_BY_DEFAULT: bool = false;
const AUTOMATIC: &str = "plugins.automatic_updates";
const CONNECTOR: &str = "plugins.connector.";
const RECENT: i64 = 20;
const ORIGIN: [&str; 10] = [
    "plugin_id",
    "registry_id",
    "registry_url",
    "version",
    "sha256",
    "key_id",
    "publisher",
    "permissions_json",
    "approved_at",
    "manifest_digest",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Previous {
    pub version: String,
    pub sha256: String,
    pub granted: BTreeSet<String>,
    pub reviewed: Option<String>,
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Rejected,
    Later,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: PluginUpdateKind,
    pub id: String,
    pub name: String,
    pub from: Option<String>,
    pub to: String,
    pub how: PluginChangeHow,
    pub at: i64,
}

const fn kind_name(kind: PluginUpdateKind) -> &'static str {
    match kind {
        PluginUpdateKind::Plugin => "plugin",
        PluginUpdateKind::Program => "program",
    }
}

pub(crate) fn previous(store: &Store, plugin: &str) -> Result<Option<Previous>, StoreError> {
    store.read(|db| {
        Ok(db
            .query_row(
                "SELECT version, sha256, granted_json, reviewed_sha256, origin_json FROM plugin_previous WHERE plugin_id = ?",
                [plugin],
                |row| {
                    Ok(Previous {
                        version: row.get(0)?,
                        sha256: row.get(1)?,
                        granted: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or_default(),
                        reviewed: row.get(3)?,
                        origin: row.get(4)?,
                    })
                },
            )
            .optional()?)
    })
}

pub(crate) fn keep(store: &Store, plugin: &str, previous: &Previous, now: i64) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "INSERT OR REPLACE INTO plugin_previous(plugin_id, version, sha256, granted_json, reviewed_sha256, origin_json, kept_at)
             VALUES (?,?,?,?,?,?,?)",
            params![
                plugin,
                previous.version,
                previous.sha256,
                crate::state::granted_json(&previous.granted),
                previous.reviewed,
                previous.origin,
                now
            ],
        )?;
        Ok(())
    })
}

pub(crate) fn forget(store: &Store, plugin: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute("DELETE FROM plugin_previous WHERE plugin_id = ?", [plugin])?;
        Ok(())
    })
}

pub(crate) fn origin(store: &Store, plugin: &str) -> Result<Option<String>, StoreError> {
    let fields: Vec<String> = ORIGIN.iter().map(|name| format!("'{name}', {name}")).collect();
    let sql = format!(
        "SELECT json_object({}) FROM plugin_registry_install WHERE plugin_id = ?",
        fields.join(", ")
    );
    store.read(|db| Ok(db.query_row(&sql, [plugin], |row| row.get(0)).optional()?))
}

pub(crate) fn restore_origin(store: &Store, plugin: &str, origin: Option<&str>) -> Result<(), StoreError> {
    let fields: Vec<String> = ORIGIN
        .iter()
        .map(|name| format!("json_extract(?1, '$.{name}')"))
        .collect();
    let sql = format!(
        "INSERT INTO plugin_registry_install({}) SELECT {}",
        ORIGIN.join(", "),
        fields.join(", ")
    );
    store.write(|db| {
        db.execute("DELETE FROM plugin_registry_install WHERE plugin_id = ?", [plugin])?;
        if let Some(origin) = origin {
            db.execute(&sql, [origin])?;
        }
        Ok(())
    })
}

pub(crate) fn stored(store: &Store, plugin: &str) -> Result<Vec<(String, String, i64)>, StoreError> {
    store.read(|db| {
        let mut statement = db.prepare("SELECT key, value, updated_at FROM plugin_storage WHERE plugin_id = ?")?;
        let rows = statement.query_map([plugin], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    })
}

pub(crate) fn restore_stored(store: &Store, plugin: &str, rows: &[(String, String, i64)]) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute("DELETE FROM plugin_storage WHERE plugin_id = ?", [plugin])?;
        for (key, value, at) in rows {
            db.execute(
                "INSERT INTO plugin_storage(plugin_id, key, value, updated_at) VALUES (?,?,?,?)",
                params![plugin, key, value, at],
            )?;
        }
        Ok(())
    })
}

pub(crate) fn choose(
    store: &Store,
    kind: PluginUpdateKind,
    id: &str,
    version: &str,
    choice: Option<Choice>,
    now: i64,
) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "DELETE FROM plugin_version_choice WHERE kind = ? AND subject_id = ? AND version = ?",
            [kind_name(kind), id, version],
        )?;
        if let Some(choice) = choice {
            let choice = match choice {
                Choice::Rejected => "rejected",
                Choice::Later => "later",
            };
            db.execute(
                "INSERT INTO plugin_version_choice(kind, subject_id, version, choice, decided_at) VALUES (?,?,?,?,?)",
                params![kind_name(kind), id, version, choice, now],
            )?;
        }
        Ok(())
    })
}

pub(crate) fn choice(
    store: &Store,
    kind: PluginUpdateKind,
    id: &str,
    version: &str,
) -> Result<Option<Choice>, StoreError> {
    store.read(|db| {
        let found: Option<String> = db
            .query_row(
                "SELECT choice FROM plugin_version_choice WHERE kind = ? AND subject_id = ? AND version = ?",
                [kind_name(kind), id, version],
                |row| row.get(0),
            )
            .optional()?;
        Ok(match found.as_deref() {
            Some("rejected") => Some(Choice::Rejected),
            Some(_) => Some(Choice::Later),
            None => None,
        })
    })
}

pub(crate) fn note(store: &Store, change: &Change) -> Result<(), StoreError> {
    let how = match change.how {
        PluginChangeHow::Owner => "owner",
        PluginChangeHow::Automatic => "automatic",
        PluginChangeHow::WentBack => "went_back",
    };
    store.write(|db| {
        db.execute(
            "INSERT INTO plugin_change(kind, subject_id, name, from_version, to_version, how, changed_at)
             VALUES (?,?,?,?,?,?,?)",
            params![
                kind_name(change.kind),
                change.id,
                change.name,
                change.from,
                change.to,
                how,
                change.at
            ],
        )?;
        db.execute(
            "DELETE FROM plugin_change WHERE id <= (SELECT MAX(id) FROM plugin_change) - ?",
            [RECENT],
        )?;
        Ok(())
    })
}

fn change(row: &rusqlite::Row<'_>) -> rusqlite::Result<Change> {
    let kind: String = row.get(0)?;
    let how: String = row.get(5)?;
    Ok(Change {
        kind: if kind == "program" {
            PluginUpdateKind::Program
        } else {
            PluginUpdateKind::Plugin
        },
        id: row.get(1)?,
        name: row.get(2)?,
        from: row.get(3)?,
        to: row.get(4)?,
        how: match how.as_str() {
            "automatic" => PluginChangeHow::Automatic,
            "went_back" => PluginChangeHow::WentBack,
            _ => PluginChangeHow::Owner,
        },
        at: row.get(6)?,
    })
}

pub(crate) fn recent(store: &Store) -> Result<Vec<Change>, StoreError> {
    store.read(|db| {
        let mut statement = db.prepare(
            "SELECT kind, subject_id, name, from_version, to_version, how, changed_at FROM plugin_change
             ORDER BY id DESC LIMIT ?",
        )?;
        let rows = statement.query_map([RECENT], change)?;
        Ok(rows.collect::<Result<_, _>>()?)
    })
}

fn setting(db: &Connection, name: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT value FROM server_setting WHERE name = ?", [name], |row| {
        row.get(0)
    })
    .optional()
}

fn set(store: &Store, name: &str, value: &str) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "INSERT INTO server_setting(name, value) VALUES (?, ?) ON CONFLICT(name) DO UPDATE SET value = excluded.value",
            [name, value],
        )?;
        Ok(())
    })
}

pub(crate) fn automatic(store: &Store) -> Result<bool, StoreError> {
    let saved = store.read(|db| Ok::<_, StoreError>(setting(db, AUTOMATIC)?))?;
    Ok(saved.map_or(AUTOMATIC_BY_DEFAULT, |saved| saved == "on"))
}

pub(crate) fn set_automatic(store: &Store, on: bool) -> Result<(), StoreError> {
    set(store, AUTOMATIC, if on { "on" } else { "off" })
}

pub(crate) fn connector_settled(store: &Store, program: &str) -> Result<bool, StoreError> {
    store.read(|db| Ok(setting(db, &format!("{CONNECTOR}{program}"))?.is_some()))
}

pub(crate) fn settle_connector(store: &Store, program: &str) -> Result<(), StoreError> {
    set(store, &format!("{CONNECTOR}{program}"), "settled")
}

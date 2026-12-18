//! The registry tables (`V63__plugin_registries.sql`), read and written as Kotlin's `PluginRegistries` does.

use std::collections::{BTreeMap, HashSet};

use wordperch_store::rusqlite::{self, Connection, OptionalExtension as _, params};

use super::Origin;
use super::wire::{RegistryKeyOut, RegistryOut};

/// Every registry with its keys, oldest first (`registries`).
pub(super) fn registries(db: &Connection) -> rusqlite::Result<Vec<RegistryOut>> {
    let mut keys: BTreeMap<String, Vec<RegistryKeyOut>> = BTreeMap::new();
    let mut statement =
        db.prepare("SELECT registry_id, key_id, added_at FROM plugin_registry_key ORDER BY added_at, key_id")?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            RegistryKeyOut {
                id: r.get(1)?,
                added_at: r.get(2)?,
            },
        ))
    })?;
    for row in rows {
        let (registry, key) = row?;
        keys.entry(registry).or_default().push(key);
    }
    let mut statement = db.prepare("SELECT id, label, url, added_at FROM plugin_registry ORDER BY added_at, id")?;
    let rows = statement.query_map([], |r| {
        let id: String = r.get(0)?;
        Ok(RegistryOut {
            keys: keys.get(&id).cloned().unwrap_or_default(),
            id,
            label: r.get(1)?,
            url: r.get(2)?,
            added_at: r.get(3)?,
        })
    })?;
    rows.collect()
}

/// A registry's trusted keys, raw, by id.
pub(super) fn keys(db: &Connection, registry: &str) -> rusqlite::Result<BTreeMap<String, Vec<u8>>> {
    let mut statement = db.prepare("SELECT key_id, public_key FROM plugin_registry_key WHERE registry_id=?")?;
    let rows = statement.query_map([registry], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// Whether a registry with this index address is already added.
pub(super) fn url_taken(db: &Connection, url: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row("SELECT 1 FROM plugin_registry WHERE url=?", [url], |_| Ok(()))
        .optional()?
        .is_some())
}

pub(super) fn insert_registry(
    db: &Connection,
    registry: &RegistryOut,
    keys: &[(String, Vec<u8>)],
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO plugin_registry(id,label,url,added_at) VALUES(?,?,?,?)",
        params![registry.id, registry.label, registry.url, registry.added_at],
    )?;
    for (id, raw) in keys {
        db.execute(
            "INSERT INTO plugin_registry_key(registry_id,key_id,public_key,added_at) VALUES(?,?,?,?)",
            params![registry.id, id, raw, registry.added_at],
        )?;
    }
    Ok(())
}

pub(super) fn remove_registry(db: &Connection, id: &str) -> rusqlite::Result<bool> {
    Ok(db.execute("DELETE FROM plugin_registry WHERE id=?", [id])? > 0)
}

/// Where each plugin installed from a registry came from (`installs`).
pub(super) fn installs(db: &Connection) -> rusqlite::Result<BTreeMap<String, Origin>> {
    let mut statement = db.prepare("SELECT plugin_id, registry_id, publisher FROM plugin_registry_install")?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get(0)?,
            Origin {
                registry: r.get(1)?,
                publisher: r.get(2)?,
            },
        ))
    })?;
    rows.collect()
}

/// The `plugin_registry_install` row an install writes.
#[derive(Debug)]
pub(super) struct Install<'a> {
    pub plugin: &'a str,
    pub registry: &'a str,
    pub registry_url: &'a str,
    pub version: &'a str,
    pub sha256: &'a str,
    pub key_id: &'a str,
    pub publisher: &'a str,
    pub permissions_json: &'a str,
    pub approved_at: i64,
}

pub(super) fn upsert_install(db: &Connection, row: &Install<'_>) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO plugin_registry_install(plugin_id,registry_id,registry_url,version,sha256,key_id,publisher,permissions_json,approved_at)
            VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(plugin_id) DO UPDATE SET registry_id=excluded.registry_id, registry_url=excluded.registry_url,
            version=excluded.version, sha256=excluded.sha256, key_id=excluded.key_id, publisher=excluded.publisher,
            permissions_json=excluded.permissions_json, approved_at=excluded.approved_at",
        params![
            row.plugin,
            row.registry,
            row.registry_url,
            row.version,
            row.sha256,
            row.key_id,
            row.publisher,
            row.permissions_json,
            row.approved_at
        ],
    )?;
    Ok(())
}

/// After an uninstall: the origin goes, and readers' choices go only with the plugin's data (`uninstalled`).
pub(super) fn uninstalled(db: &Connection, plugin: &str, delete_data: bool) -> rusqlite::Result<()> {
    db.execute("DELETE FROM plugin_registry_install WHERE plugin_id=?", [plugin])?;
    if delete_data {
        db.execute("DELETE FROM plugin_reader_choice WHERE plugin_id=?", [plugin])?;
    }
    Ok(())
}

/// The plugins `reader` turned on (`choices`).
pub(super) fn choices(db: &Connection, reader: &str) -> rusqlite::Result<HashSet<String>> {
    let mut statement = db.prepare("SELECT plugin_id FROM plugin_reader_choice WHERE principal_id=?")?;
    let rows = statement.query_map([reader], |r| r.get(0))?;
    rows.collect()
}

pub(super) fn choose(db: &Connection, reader: &str, plugin: &str, on: bool, at: i64) -> rusqlite::Result<()> {
    if on {
        db.execute(
            "INSERT INTO plugin_reader_choice(principal_id,plugin_id,turned_on_at) VALUES(?,?,?) ON CONFLICT DO NOTHING",
            params![reader, plugin, at],
        )?;
    } else {
        db.execute(
            "DELETE FROM plugin_reader_choice WHERE principal_id=? AND plugin_id=?",
            params![reader, plugin],
        )?;
    }
    Ok(())
}

use std::collections::HashSet;
use std::sync::LazyLock;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_store::{CachedReads as _, Store, StoreError};

const BUILDS: &str = include_str!("../../../plugins/fixtures/SHA256SUMS");
const SETTING: &str = "plugins.developer";
const ON: &str = "on";
const KEPT: &str = "kept";

pub const DEVELOPER_OFF: &str =
    "WordPerch hasn't reviewed this plugin. Turn on developer plugins in Admin, Plugins to use it.";

static SHIPPED: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    BUILDS
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, file)| file.starts_with("../") && !file.starts_with("../samples/"))
        .map(|(digest, _)| digest)
        .collect()
});

pub fn shipped(sha256: &str) -> bool {
    SHIPPED.contains(sha256)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Developer {
    pub on: bool,
    pub kept: bool,
}

fn value(db: &Connection) -> rusqlite::Result<Option<String>> {
    db.query_row_cached("SELECT value FROM server_setting WHERE name = ?", [SETTING], |row| {
        row.get(0)
    })
    .optional()
}

pub fn developer(store: &Store) -> Result<Developer, StoreError> {
    let saved = store.read(|db| value(db).map_err(StoreError::Sqlite))?;
    let kept = saved.as_deref() == Some(KEPT);
    Ok(Developer {
        on: kept || saved.as_deref() == Some(ON),
        kept,
    })
}

pub fn set_developer(store: &Store, on: bool) -> Result<(), StoreError> {
    store.write(|db| {
        db.execute(
            "INSERT INTO server_setting(name, value) VALUES (?, ?) ON CONFLICT(name) DO UPDATE SET value = excluded.value",
            [SETTING, if on { ON } else { "off" }],
        )
        .map(|_| ())
        .map_err(StoreError::Sqlite)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_plugins_a_release_carries_are_shipped() {
        let digest = |file: &str| {
            BUILDS
                .lines()
                .find(|line| line.ends_with(file))
                .and_then(|line| line.split_once("  "))
                .map_or_else(|| panic!("{file} is listed"), |(digest, _)| digest)
        };
        assert!(shipped(digest("../open-library/openlibrary.wasm")));
        assert!(!shipped(digest("../samples/hello-assistant/hello-assistant.wasm")));
        assert!(!shipped(digest("minimal/minimal.wasm")));
        assert!(!shipped(""));
    }
}

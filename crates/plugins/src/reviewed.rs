use std::collections::HashSet;
use std::sync::LazyLock;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_core::language::Language;
use wordperch_store::{CachedReads as _, Store, StoreError};

const BUILDS: &str = include_str!("../../../plugins/fixtures/SHA256SUMS");
const DRAFT_USERS: &str = include_str!("../../../plugins/draft/allowed.sha256");
const SETTING: &str = "plugins.developer";
const ON: &str = "on";
const KEPT: &str = "kept";

pub(crate) fn developer_off(language: Language) -> &'static str {
    language.pick(
        "WordPerch hasn't reviewed this plugin. To use it, turn on Developer plugins under Plugins, Custom plugins.",
        "WordPerch no ha revisado este complemento. Para usarlo, activa Complementos de desarrollador en \
         Complementos, Complementos propios.",
    )
}

static SHIPPED: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    BUILDS
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, file)| file.starts_with("../shelf/"))
        .map(|(digest, _)| digest)
        .collect()
});

pub fn shipped(sha256: &str) -> bool {
    SHIPPED.contains(sha256)
}

pub(crate) fn may_use_drafts(sha256: &str) -> bool {
    let allowed = |line: &str| line.split_once("  ").is_some_and(|(digest, _)| digest == sha256);
    shipped(sha256) || DRAFT_USERS.lines().any(allowed)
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
        assert!(shipped(digest("../shelf/openlibrary.wasm")));
        assert!(!shipped(digest("../samples/hello-assistant/hello-assistant.wasm")));
        assert!(!shipped(digest("minimal/minimal.wasm")));
        assert!(!shipped(""));
    }

    #[test]
    fn only_our_own_plugins_use_interfaces_that_are_still_a_draft() {
        for line in DRAFT_USERS.lines() {
            let (digest, file) = line.split_once("  ").unwrap();
            let extension = std::path::Path::new(file).extension();
            assert!(digest.len() == 64 && extension == Some("wasm".as_ref()), "{line}");
            assert!(may_use_drafts(digest));
        }
        let sample = BUILDS.lines().find(|line| line.ends_with("hello-video.wasm")).unwrap();
        assert!(!may_use_drafts(sample.split_once("  ").unwrap().0));
        assert!(!may_use_drafts(""));
    }
}

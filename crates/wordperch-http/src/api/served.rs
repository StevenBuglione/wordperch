//! Whether this server serves the library readers sign in to: Kotlin's `LibrarySetup.active != null`, decided by
//! Rust's own rule (M10 slice 4) instead of asking the Kotlin child's `GET /capabilities`.
//!
//! Kotlin opens the first library at start (`LibrarySetup.load`), when the owner connects one (`configure`), when a
//! replacement is activated (`replace`) and when the libraries are reloaded (`reload`). Each time it needs the same
//! things, and serves the library once they all hold:
//!
//! - a first library in the database, or else `WORDPERCH_KAVITA_URL`, which `load` makes the first library;
//! - its address passing `Kavita.parse` (HTTP only with `WORDPERCH_ALLOW_PRIVATE_HTTP=true`);
//! - the installation key loading from `WORDPERCH_KEY_FILE`;
//! - for HTTPS, the CA bundle in `WORDPERCH_KAVITA_CA_FILE` loading, when one is set.
//!
//! Kotlin never stops serving a library once it does (`active` is only ever replaced), so a yes is kept for the life
//! of the process. A no is asked again each time, which also covers the moments Kotlin opens the library later: the
//! owner's setup, a replacement and a reload all leave these conditions holding. The one difference: a key file or
//! CA bundle fixed while the server runs is used at once, where Kotlin waits for its next start or reload.

use std::sync::atomic::Ordering;

use wordperch_accounts::Error;
use wordperch_library::source;

use super::Api;
use super::account::Stop;

/// Kotlin's reply when a route needs the library and none is served: 503 `reader_unavailable`. A served library has
/// the installation key and its Kavita client, so a route that finds either missing answers this.
pub(super) fn unavailable() -> Stop {
    Stop::Fail(Error::Failure("reader_unavailable"))
}

impl Api {
    /// Whether this server serves the library readers sign in to (Kotlin `setup.active != null`), by the rule above.
    /// Made the first library from `WORDPERCH_KAVITA_URL` when there is none, as Kotlin's start does.
    pub(crate) async fn serves_library(&self) -> bool {
        if self.served.load(Ordering::Acquire) {
            return true;
        }
        let served = self.opens_library().await;
        if served {
            self.served.store(true, Ordering::Release);
        }
        served
    }

    /// `LibrarySetup.load`'s checks, in its order, and its write of the first library when every check holds.
    async fn opens_library(&self) -> bool {
        let Ok(store) = self.store() else { return false };
        let read = store.clone();
        let existing = tokio::task::spawn_blocking(move || {
            read.read(|db| Ok::<_, wordperch_accounts::Error>(source::active(db)?))
        })
        .await
        .ok()
        .and_then(Result::ok);
        let Some(existing) = existing else { return false };
        let Some(origin) = existing
            .as_ref()
            .map(|s| s.origin.as_str())
            .or(self.config.kavita_url.as_deref())
        else {
            return false;
        };
        let Some(base) = source::origin(origin, self.config.identity.allow_http) else {
            return false;
        };
        if self.aead().is_none() || self.kavita(&base).is_none() {
            return false;
        }
        if existing.is_some() {
            return true;
        }
        tokio::task::spawn_blocking(move || store.write(|tx| source::active_or_install(tx, &base)))
            .await
            .is_ok_and(|written| written.is_ok())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

    use std::path::Path;
    use std::sync::Arc;

    use super::*;
    use crate::api::{ApiConfig, Startup};
    use crate::proxy::Upstream;

    fn migrated(state: &Path) -> rusqlite::Connection {
        let db = rusqlite::Connection::open(state.join(wordperch_store::DATABASE_FILE)).unwrap();
        db.execute_batch(
            "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
        )
        .unwrap();
        for migration in wordperch_store::migrations() {
            let sql = if migration.transactional {
                format!("BEGIN;\n{}\nCOMMIT;", migration.sql)
            } else {
                migration.sql.to_owned()
            };
            db.execute_batch(&sql).unwrap();
        }
        db
    }

    fn api(state: &Path, key: bool, kavita_url: Option<&str>) -> Api {
        let key_file = state.join("key");
        if key && !key_file.exists() {
            wordperch_crypto::tink::Keyset::generate()
                .unwrap()
                .write_new(&key_file)
                .unwrap();
        }
        let config = ApiConfig {
            state: state.to_owned(),
            assets: state.join("assets"),
            backups: state.join("backups"),
            origins: Vec::new(),
            identity: wordperch_accounts::identity::Environment::read(&|_| None, &[], "", "", 8785).unwrap(),
            key_file: Some(key_file),
            kavita_url: kavita_url.map(str::to_owned),
            kavita_ca: None,
            admit_readers: false,
            catalog_syncs: true,
            catalog_page_size: 30,
            local_model: false,
            boot: "b".repeat(16),
            push: crate::PushOptions::read(&|_| None, "").unwrap(),
            push_round: std::time::Duration::from_secs(60),
            automation: crate::AutomationOptions::read(&|_| None),
            intelligence: crate::api::Intelligence::default(),
            ai: crate::AiOptions::default(),
            plugins: crate::api::Plugins::default(),
        };
        let (_ready, waiting) = tokio::sync::watch::channel(false);
        Api::new(config, String::new(), Upstream::new(9, waiting), Startup::default())
    }

    fn sources(db: &rusqlite::Connection) -> Vec<String> {
        let mut query = db.prepare("SELECT base_url FROM library_connection").unwrap();
        query.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    }

    /// Kotlin's `load`: `WORDPERCH_KAVITA_URL` becomes the first library only once the key loads, and a served library
    /// stays served.
    #[tokio::test]
    async fn the_environments_library_is_served_once_the_key_loads() {
        let dir = tempfile::tempdir().unwrap();
        let db = migrated(dir.path());
        assert!(!Arc::new(api(dir.path(), false, None)).serves_library().await);
        let keyless = api(dir.path(), false, Some(" https://kavita.test/ "));
        assert!(!keyless.serves_library().await);
        assert!(sources(&db).is_empty(), "nothing is written before every check holds");

        let api = api(dir.path(), true, Some(" https://kavita.test/ "));
        assert!(api.serves_library().await);
        assert_eq!(sources(&db), ["https://kavita.test"]);
        std::fs::remove_file(dir.path().join("key")).unwrap();
        assert!(api.serves_library().await, "Kotlin never stops serving a library");
        assert_eq!(sources(&db).len(), 1);
    }

    /// A stored address Kotlin's `Kavita.parse` refuses (HTTP without `WORDPERCH_ALLOW_PRIVATE_HTTP`) serves nothing,
    /// whatever the environment names.
    #[tokio::test]
    async fn a_stored_address_kotlin_refuses_serves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let db = migrated(dir.path());
        db.execute_batch(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
             INSERT INTO library_active_source VALUES(1, 'c1');",
        )
        .unwrap();
        assert!(!api(dir.path(), true, Some("https://other.test")).serves_library().await);
        assert_eq!(sources(&db), ["http://kavita.test"]);
    }
}

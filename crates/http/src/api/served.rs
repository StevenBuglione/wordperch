use std::sync::Arc;
use std::sync::atomic::Ordering;
use wordperch_library_api::source::SourceCalls as _;

use wordperch_store::Error;

use super::Api;
use super::account::Stop;
use crate::Services;

pub(super) fn unavailable() -> Stop {
    Stop::Fail(Error::Failure("reader_unavailable"))
}

pub(super) fn sent_later(refused: Stop) -> Stop {
    if matches!(refused, Stop::Fail(Error::Failure("no_library"))) {
        unavailable()
    } else {
        refused
    }
}

impl<S: Services> Api<S> {
    pub(super) async fn serves_books(&self) -> bool {
        use wordperch_accounts_api::household::Household as _;
        use wordperch_library_api::members::Members as _;
        if self.serves_library().await {
            return true;
        }
        let Ok(store) = self.store() else { return false };
        tokio::task::spawn_blocking(move || {
            store
                .read(|db| {
                    let connected = S::LibraryMembers::libraries(db, false)?
                        .libraries
                        .iter()
                        .any(|library| !library.first && library.state != "disabled");
                    Ok::<_, Error>(connected || S::AccountsHousehold::progress(db)?.readers > 0)
                })
                .unwrap_or(false)
        })
        .await
        .unwrap_or(false)
    }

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

    async fn opens_library(&self) -> bool {
        let Ok(store) = self.store() else { return false };
        let read = Arc::clone(&store);
        let existing =
            tokio::task::spawn_blocking(move || read.read(|db| Ok::<_, Error>(S::LibrarySource::active(db)?)))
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
        let Some(base) = S::LibrarySource::origin(origin, self.config.identity.allow_http) else {
            return false;
        };
        if self.aead().is_none() || self.kavita(&base).is_none() {
            return false;
        }
        if existing.is_some() {
            return true;
        }
        tokio::task::spawn_blocking(move || store.write(|tx| S::LibrarySource::active_or_install(tx, &base)))
            .await
            .is_ok_and(|written| written.is_ok())
    }
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(super) mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use super::*;
    use crate::api::{ApiConfig, Startup};

    pub(in crate::api) fn migrated(state: &Path) -> rusqlite::Connection {
        static TEMPLATE: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
            let dir = tempfile::tempdir().unwrap();
            drop(freshly_migrated(dir.path()));
            std::fs::read(dir.path().join(wordperch_store::DATABASE_FILE)).unwrap()
        });
        let file = state.join(wordperch_store::DATABASE_FILE);
        std::fs::write(&file, TEMPLATE.as_slice()).unwrap();
        let db = rusqlite::Connection::open(file).unwrap();
        wordperch_store::filing::register(&db).unwrap();
        db
    }

    fn freshly_migrated(state: &Path) -> rusqlite::Connection {
        let db = rusqlite::Connection::open(state.join(wordperch_store::DATABASE_FILE)).unwrap();
        db.execute_batch(
            "PRAGMA synchronous=OFF;
             CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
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

    pub(in crate::api) fn api(state: &Path, key: bool, kavita_url: Option<&str>) -> Api<crate::Tested> {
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
            identity: wordperch_accounts_api::identity::Environment::read(&|_| None, &[], "", "", 8785).unwrap(),
            key_file: Some(key_file),
            kavita_url: kavita_url.map(str::to_owned),
            kavita_ca: None,
            catalog_page_size: 30,
            boot: "b".repeat(16),
            push: crate::PushOptions::read(&|_| None, "").unwrap(),
            push_round: std::time::Duration::from_secs(60),
            automation: crate::AutomationOptions::read(&|_| None),
            intelligence: crate::api::Intelligence::default(),
            ai: crate::AiOptions::default(),
            plugins: crate::api::Plugins {
                folder: state.join("plugins"),
                shelf: crate::api::marketplace::tests::shelf::repository(),
            },
            shared: state.join("music-files"),
            address: None,
            updates: Some(state.join("updates")).filter(|folder| folder.exists()),
            upkeep: crate::api::Upkeep::default(),
            development_mode: false,
        };
        Api::<crate::Tested>::new(config, String::new(), Startup::default())
    }

    fn sources(db: &rusqlite::Connection) -> Vec<String> {
        let mut query = db.prepare("SELECT base_url FROM library_connection").unwrap();
        query.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    }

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
        assert!(api.serves_library().await, "a served library stays served");
        assert_eq!(sources(&db).len(), 1);
    }

    #[tokio::test]
    async fn a_stored_address_the_parser_refuses_serves_nothing() {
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

    #[tokio::test]
    async fn a_server_with_only_its_own_books_is_ready_for_a_tv() {
        let dir = tempfile::tempdir().unwrap();
        let db = migrated(dir.path());
        let api = Arc::new(api(dir.path(), true, None));
        let ready = async || {
            let asked = axum::extract::Request::get("/api/v2/capabilities")
                .body(axum::body::Body::empty())
                .unwrap();
            let reply = crate::api::sessions::capabilities(&api, asked).await;
            let body = axum::body::to_bytes(reply.into_body(), 1024).await.unwrap();
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["libraryConfigured"]
                .as_bool()
                .unwrap()
        };
        assert!(!ready().await, "nobody has set this server up");
        db.execute_batch(
            "INSERT INTO library_connection(id, base_url) VALUES('native-folders', '');
             INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at)
                 VALUES('native-folders', 'books', 'Books', 'folder', 1, 1, X'01', 0);",
        )
        .unwrap();
        assert!(
            ready().await,
            "a TV can be paired with a server that has books and no Kavita"
        );
        assert!(
            !api.serves_library().await,
            "no library outside this server is connected"
        );
        assert!(
            crate::api::jobs::registered(&api).await.library,
            "work on its own books can be paused"
        );
    }

    #[test]
    fn the_start_up_writes_wait_for_a_served_library() {
        let dir = tempfile::tempdir().unwrap();
        let db = migrated(dir.path());
        db.execute_batch(
            "INSERT INTO installation(singleton,id) VALUES (1,'test-installation');
             INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'https://kavita.test');
             INSERT INTO library_active_source VALUES(1, 'c1');
             INSERT INTO library_series(id) VALUES('w1');
             INSERT INTO library_copy VALUES('w1', 'w1', 'c1', '9', '1', 'origin', 0, NULL);
             INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen)
                 VALUES('c1', '9', '90', 'T', 'T', '', '', 0);
             INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title,
                 sort_title, isbn, added_at) VALUES('c1', '9', '1', 'w1', 'w1', 0, 'T', 'T', '0-306-40615-2', '');",
        )
        .unwrap();
        let state = |db: &rusqlite::Connection| -> (Option<String>, i64) {
            let isbn = db
                .query_row("SELECT isbn13 FROM catalog_book", [], |r| r.get(0))
                .unwrap();
            let in_vault = db
                .query_row("SELECT key_in_vault FROM library_reader", [], |r| r.get(0))
                .unwrap();
            (isbn, in_vault)
        };
        let keyless = api(dir.path(), false, None);
        let key_file = dir.path().join("key");
        let keyset = wordperch_crypto::tink::Keyset::generate().unwrap();
        let sealed = keyset
            .aead()
            .unwrap()
            .encrypt(
                b"synthetic-kavita-key",
                &wordperch_crypto::aad::kavita_key("c1", "r1", "5"),
            )
            .unwrap();
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('r1','c1',5,'ann',?,1)",
            [sealed],
        )
        .unwrap();
        super::super::library_start::before_serving::<crate::Tested>(&keyless.config);
        assert_eq!(state(&db), (None, 0), "no key: the library is not served");
        keyset.write_new(&key_file).unwrap();
        super::super::library_start::before_serving::<crate::Tested>(&api(dir.path(), true, None).config);
        assert_eq!(state(&db), (Some("9780306406157".to_owned()), 1));
    }
}

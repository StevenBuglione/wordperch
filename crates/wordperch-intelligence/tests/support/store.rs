//! The real schema in a temporary database, with readers `ann` and `bob` and the book `b1`, and a library that lets
//! the reader open every book and finds nothing changed.

#![allow(dead_code, reason = "each test file uses part of it")]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts::Error;
use wordperch_intelligence::gate::Library;
use wordperch_store::{DATABASE_FILE, Store, migrations};

pub(crate) fn store() -> (tempfile::TempDir, Arc<Store>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
    )
    .unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'01',1);
         INSERT INTO library_series(id) VALUES('b1');",
    )
    .unwrap();
    drop(db);
    (dir, Arc::new(Store::open(&path).unwrap()))
}

/// A library that lets the reader open every book and finds nothing changed.
pub(crate) struct Open;

impl Library for Open {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, Error>> + Send + 'a>> {
        Box::pin(async { Ok("The Lantern".to_owned()) })
    }

    fn evidence(&self, _db: &Connection) -> Result<(), Error> {
        Ok(())
    }
}

/// The operation id the gate's calls in these tests run as.
pub(crate) const OP: &str = "5eedd100-0000-4000-8000-0000000000a1";

/// An account's route as Activity and the gate see it, wrapping `connections` under `id`.
pub(crate) fn entry(
    id: &'static str,
    connections: wordperch_intelligence::providers::readers::ReaderProviders,
) -> wordperch_intelligence::providers::accounts::Entry {
    wordperch_intelligence::providers::accounts::Entry {
        id,
        label: "Synthetic",
        domain: "example.invalid",
        connections: Arc::new(connections),
        method: "api_key",
        slot: None,
        not_for: Arc::new(|_| None),
        harness: None,
        cost: None,
        data_handling: None,
    }
}

/// A call to `task` about `b1` for `ann` on the route's own model, as the reader's settings stood at `preferences`.
pub(crate) fn call(
    route: &wordperch_intelligence::providers::routes::AccountRoute,
    task: &str,
    preferences: i64,
) -> wordperch_intelligence::gate::Call {
    wordperch_intelligence::gate::Call {
        reader: "ann".into(),
        book: "b1".into(),
        task: task.into(),
        choice: wordperch_intelligence::gate::Choice {
            route: route.gate(&route.model),
            model: route.model.clone(),
            preferences,
            book: 0,
            task: task.into(),
        },
        operation: Some(OP.into()),
        title: None,
        compares: None,
        study: None,
    }
}

/// The state of the receipt for [`OP`], if one was written.
pub(crate) fn receipt(store: &Store) -> Option<String> {
    store
        .read(|db| {
            use rusqlite::OptionalExtension as _;
            db.query_row("SELECT state FROM ai_operation WHERE id=?", [OP], |r| r.get(0))
                .optional()
                .map_err(Error::from)
        })
        .unwrap()
}

/// A plain Explain from a study page (`StudySpec` with the meaning lens) over `passages`.
pub(crate) fn study_explain(passages: &[&str]) -> wordperch_intelligence::providers::TaskRequest {
    wordperch_intelligence::providers::TaskRequest {
        study: Some(wordperch_intelligence::providers::task::StudySpec {
            mode: "explain".into(),
            count: 1,
            lens: None,
            depth: None,
            focus: vec![],
        }),
        ..wordperch_intelligence::providers::TaskRequest::new(
            "ann",
            "explain",
            passages.iter().map(|p| (*p).to_owned()).collect(),
        )
    }
}

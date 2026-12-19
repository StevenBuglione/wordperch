mod common;

use std::sync::Arc;

use rusqlite::Connection;
use tempfile::TempDir;
use wordperch_plugins::Host;
use wordperch_plugins::registry::Registries;
use wordperch_plugins_api::contract::{Bench, GREETER, GREETER_PERMISSIONS, Packages, Published};
use wordperch_plugins_api::plugins_contract;
use wordperch_store::{DATABASE_FILE, Sqlite, Store, migrations};
use wordperch_testkit::registry::{Entry, Registry};

const SEED: &str = r"
INSERT INTO library_connection(id, generation, base_url) VALUES('source', 1, 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 1, 'Ada', x'01', 1),
    ('other', 'source', 2, 'Bo', x'02', 1);
";

#[expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]
fn database(dir: &TempDir) -> Arc<Store> {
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
    db.execute_batch(SEED).unwrap();
    drop(db);
    Arc::new(Store::open(&path).unwrap())
}

#[expect(clippy::unwrap_used, reason = "a stand-in that cannot start fails the test")]
fn fresh() -> ((TempDir, Registry), Bench<Store>) {
    let dir = tempfile::tempdir().unwrap();
    let store = database(&dir);
    let greeter = common::fixture("greeter-v1");
    let mut entry = Entry::new(GREETER, "1.0.0", greeter.to_vec());
    entry.name = "Greeter".into();
    entry.permissions = GREETER_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect();
    let stand_in = Registry::start(vec![entry]).unwrap();
    let bench = Bench {
        store,
        folder: dir.path().join("plugins"),
        packages: Packages {
            greeter,
            greeter_upgrade: common::fixture("greeter-v2"),
            minimal: common::fixture("minimal"),
            views: common::fixture("view-lab"),
        },
        registry: Published {
            url: stand_in.index_url(),
            key: stand_in.public_key(),
        },
    };
    ((dir, stand_in), bench)
}

#[expect(clippy::unwrap_used, reason = "registries that cannot be made fail the test")]
fn reaching(store: Arc<Store>) -> Registries {
    Registries::new(store).unwrap().allowing_loopback_http_for_tests()
}

plugins_contract!(Sqlite, Host, Registries, fresh(), reaching);

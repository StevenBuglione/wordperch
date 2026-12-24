#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use common::Lab;
use rusqlite::Connection;
use rusqlite::backup::Backup;
use wordperch_library_provider_api::{LibraryFailure, LibraryProvider as _};
use wordperch_plugins::library_provider::WasmLibraryProvider;
use wordperch_plugins::{blocks, package, reviewed};
use wordperch_plugins_api::host::KAVITA;
use wordperch_store::{DATABASE_FILE, StoreError};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

const OFF: &str = "UPDATE plugin_installation SET enabled = 0";
const ON: &str = "UPDATE plugin_installation SET enabled = 1";
const ANOTHER_PROCESS: &str = "WORDPERCH_TEST_ANOTHER_PROCESS";

struct Connected {
    lab: Lab,
    kavita: FakeKavita,
    open: WasmLibraryProvider,
}

impl Connected {
    async fn new() -> Self {
        let lab = Lab::new(|_| {});
        lab.stock("kavita/wordperch-kavita.wasm").await;
        let kavita = FakeKavita::start().unwrap();
        let open = lab.host.open_provider(KAVITA, &kavita.base(), None).await.unwrap();
        let connected = Self { lab, kavita, open };
        connected.allowed("installed").await;
        connected
    }

    fn database(&self) -> PathBuf {
        self.lab.dir.path().join(DATABASE_FILE)
    }

    async fn opens(&self) -> bool {
        let opened = self.lab.host.open_provider(KAVITA, &self.kavita.base(), None).await;
        opened.is_some()
    }

    async fn allowed(&self, when: &str) {
        for _ in 0..2 {
            assert_eq!(
                self.open.account(READER.secret).await.unwrap().name,
                READER.name,
                "{when}"
            );
            assert!(self.opens().await, "{when}");
        }
    }

    async fn refused(&self, when: &str) {
        for _ in 0..2 {
            let answer = self.open.account(READER.secret).await.map(|account| account.name);
            assert_eq!(answer, Err(LibraryFailure::UNAVAILABLE), "{when}");
            assert!(!self.opens().await, "{when}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_library_stops_as_soon_as_its_plugin_is_turned_off_blocked_or_removed() {
    let connected = Connected::new().await;
    let (host, store) = (&connected.lab.host, &connected.lab.store);
    host.set_enabled(KAVITA, false).await.unwrap();
    connected.refused("turned off").await;
    host.set_enabled(KAVITA, true).await.unwrap();
    connected.allowed("turned on again").await;

    let digest = host.info(KAVITA).unwrap().unwrap().sha256.unwrap();
    let list = |serial: i64, packages: serde_json::Value| {
        serde_json::json!({"format": 1, "serial": serial, "packages": packages}).to_string()
    };
    let blocked = list(
        1,
        serde_json::json!([{"sha256": digest, "reason": "A synthetic reason."}]),
    );
    blocks::accept(store, blocks::WORDPERCH, blocked.as_bytes(), 1).unwrap();
    connected.refused("blocked").await;
    let cleared = list(2, serde_json::json!([]));
    blocks::accept(store, blocks::WORDPERCH, cleared.as_bytes(), 2).unwrap();
    connected.allowed("no longer blocked").await;

    assert!(host.uninstall(KAVITA, true).await.unwrap());
    connected.refused("removed").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_library_opened_before_an_update_never_runs_on_the_old_approval() {
    let connected = Connected::new().await;
    let (host, store) = (&connected.lab.host, &connected.lab.store);
    let file = connected.lab.dir.path().join(format!("plugins/{KAVITA}.wasm"));
    let bytes = std::fs::read(file).unwrap();
    let mut manifest: serde_json::Value = {
        let found = bytes
            .windows(package::SECTION.len())
            .rposition(|at| at == package::SECTION.as_bytes());
        let after = &bytes[found.unwrap() + package::SECTION.len()..];
        serde_json::Deserializer::from_slice(after)
            .into_iter()
            .next()
            .unwrap()
            .unwrap()
    };
    manifest["version"] = "99.0.0".into();
    let newer: Arc<[u8]> = package::with_manifest(&bytes, &manifest.to_string()).into();
    host.install(newer).await.unwrap();
    connected.refused("updated, not approved").await;

    let asked = host.info(KAVITA).unwrap().unwrap().permissions.unwrap();
    host.approve(KAVITA, &asked).await.unwrap();
    assert!(connected.opens().await, "the new version is approved");
    assert_eq!(
        connected.open.account(READER.secret).await.map(|account| account.name),
        Err(LibraryFailure::UNAVAILABLE),
        "the old version is not"
    );
    reviewed::set_developer(store, false).unwrap();
    assert!(!connected.opens().await, "developer plugins are off");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_that_is_rolled_back_changes_nothing_and_a_committed_one_counts_at_once() {
    let connected = Connected::new().await;
    let other = Connection::open(connected.database()).unwrap();
    other.execute_batch(&format!("BEGIN IMMEDIATE; {OFF};")).unwrap();
    connected.allowed("turned off, not committed").await;
    other.execute_batch("ROLLBACK").unwrap();
    connected.allowed("rolled back").await;

    let failed: Result<(), StoreError> = connected.lab.store.write(|db| {
        db.execute(OFF, [])?;
        Err(StoreError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
    });
    assert!(failed.is_err());
    connected.allowed("the server's own write failed").await;

    other
        .execute_batch(&format!("BEGIN IMMEDIATE; {OFF}; COMMIT;"))
        .unwrap();
    connected.refused("committed").await;
    other.execute_batch(&format!("BEGIN IMMEDIATE; {ON};")).unwrap();
    connected.refused("turned on, not committed").await;
    other.execute_batch("ROLLBACK").unwrap();
    connected.refused("still off").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_made_by_another_process_counts_at_once() {
    let connected = Connected::new().await;
    let elsewhere = async |sql: &str| {
        let done = tokio::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "the_other_process", "--ignored"])
            .env(ANOTHER_PROCESS, connected.database())
            .env("SQL", sql)
            .output()
            .await
            .unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    elsewhere(OFF).await;
    connected.refused("turned off elsewhere").await;
    elsewhere(ON).await;
    connected.allowed("turned on elsewhere").await;
    elsewhere("DELETE FROM plugin_installation").await;
    connected.refused("removed elsewhere").await;
}

#[test]
#[ignore = "another test runs it as a second process"]
fn the_other_process() {
    let Some(database) = std::env::var_os(ANOTHER_PROCESS) else {
        return;
    };
    let db = Connection::open(database).unwrap();
    assert_eq!(db.execute(&std::env::var("SQL").unwrap(), []).unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_backup_put_back_counts_at_once() {
    let connected = Connected::new().await;
    let host = &connected.lab.host;
    let copy = connected.lab.dir.path().join("copy.sqlite3");
    host.set_enabled(KAVITA, false).await.unwrap();
    connected.lab.store.backup(&copy).unwrap();
    host.set_enabled(KAVITA, true).await.unwrap();
    connected.allowed("before the backup is put back").await;

    let from = Connection::open(&copy).unwrap();
    let mut live = Connection::open(connected.database()).unwrap();
    Backup::new(&from, &mut live).unwrap().step(-1).unwrap();
    connected.refused("the backup had it turned off").await;
}

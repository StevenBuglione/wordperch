#![allow(dead_code, reason = "each test file uses part of it")]
#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "the helpers fail the test the way a test would"
)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;
use wordperch_plugins::bindings::exports::wordperch::plugin::endpoints::{Request, Response};
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, Caller as WitCaller, Method};
use wordperch_plugins::folders::Shared;
use wordperch_plugins::http::Recorded;
use wordperch_plugins::{BookFacts, CALL_TIMEOUT, CallError, Caller, Host, Library, Options, Running, Services};
use wordperch_store::{DATABASE_FILE, Store, migrations};

pub(crate) const LAB: &str = "fixture.host-lab";
pub(crate) const LAB_PERMISSIONS: &[&str] = &[
    "storage",
    "library:read",
    "network:upstream.example",
    "events:highlight.created",
];
pub(crate) const ANN: &str = "5eef2000-0000-4000-8000-00000000000a";
pub(crate) const BOB: &str = "5eef2000-0000-4000-8000-00000000000b";

pub(crate) fn ann() -> Caller {
    Caller::Reader(ANN.into())
}

pub(crate) fn bob() -> Caller {
    Caller::Reader(BOB.into())
}

pub(crate) fn store(dir: &std::path::Path) -> Arc<Store> {
    let path = dir.join(DATABASE_FILE);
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
    drop(db);
    Arc::new(Store::open(&path).unwrap())
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fixtures")
}

pub(crate) fn fixture(name: &str) -> Arc<[u8]> {
    let file = format!("{name}/{name}.wasm");
    let bytes = std::fs::read(fixtures().join(&file)).expect("the fixture");
    let sums = std::fs::read_to_string(fixtures().join("SHA256SUMS")).expect("SHA256SUMS");
    let recorded = sums
        .lines()
        .find(|line| line.ends_with(&format!("  {file}")))
        .expect("the fixture's digest");
    assert_eq!(
        &recorded[..64],
        wordperch_plugins::package::sha256(&bytes),
        "{file} differs from SHA256SUMS"
    );
    bytes.into()
}

pub(crate) fn lab_with(version: &str, id: &str, permissions: &[&str]) -> Arc<[u8]> {
    let manifest = serde_json::json!({
        "id": id, "name": "Host Lab", "version": version, "api": 2, "permissions": permissions,
        "settings": [{"key": "mode", "label": "Mode"}, {"key": "token", "label": "Token", "type": "SECRET"}],
    });
    wordperch_plugins::package::with_manifest(&fixture("host-lab"), &manifest.to_string()).into()
}

#[derive(Debug)]
pub(crate) struct OneBook;

impl Library for OneBook {
    fn book(&self, caller: &Caller, id: &str) -> Option<BookFacts> {
        (id == "b1" && *caller == ann()).then(|| BookFacts {
            id: "b1".into(),
            title: "A Synthetic Book".into(),
            authors: vec!["Ada Example".into()],
        })
    }
}

pub(crate) struct Lab {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) store: Arc<Store>,
    pub(crate) http: Arc<Recorded>,
    pub(crate) log: Arc<Mutex<Vec<String>>>,
    pub(crate) host: Host,
}

impl Lab {
    pub(crate) fn new(configure: impl FnOnce(&mut Options)) -> Self {
        Self::with_clock(Arc::new(|| 1_766_000_000), configure)
    }

    pub(crate) fn with_clock(clock: wordperch_plugins::imports::Clock, configure: impl FnOnce(&mut Options)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let folders = Arc::new(Shared::new(dir.path().join("shared")));
        Self::sharing(dir, folders, clock, configure)
    }

    pub(crate) fn sharing(
        dir: tempfile::TempDir,
        folders: Arc<Shared>,
        clock: wordperch_plugins::imports::Clock,
        configure: impl FnOnce(&mut Options),
    ) -> Self {
        let store = store(dir.path());
        let http = Recorded::new();
        let log = Arc::new(Mutex::new(Vec::new()));
        let lines = Arc::clone(&log);
        let services = Services {
            store: Arc::clone(&store),
            http: Arc::<Recorded>::clone(&http),
            library: Arc::new(OneBook),
            folders,
            log: Arc::new(move |line| lines.lock().unwrap().push(line.to_owned())),
            clock,
        };
        let mut options = Options::default().for_tests();
        options.poll = Duration::from_millis(100);
        options.settle = Duration::from_millis(50);
        configure(&mut options);
        wordperch_plugins::reviewed::set_developer(&store, true).unwrap();
        let host = Host::new(dir.path().join("plugins"), services, options).unwrap();
        Self {
            dir,
            store,
            http,
            log,
            host,
        }
    }

    pub(crate) async fn stock(&self, package: &str) {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        let bytes = std::fs::read(folder.join(package)).expect("a package");
        let asked = wordperch_plugins::package::manifest(&bytes).unwrap().permissions;
        let info = self.host.install(bytes.into()).await.unwrap();
        self.host.approve(&info.id, &asked).await.unwrap();
    }

    pub(crate) async fn running_lab(&self) -> Arc<Running> {
        self.host.install(fixture("host-lab")).await.unwrap();
        let permissions: Vec<String> = LAB_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect();
        self.host.approve(LAB, &permissions).await.unwrap();
        self.host.plugin(LAB).expect("running")
    }

    pub(crate) fn logged(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub(crate) fn row(&self, plugin: &str, key: &str) -> Option<String> {
        let db = Connection::open(self.dir.path().join(DATABASE_FILE)).unwrap();
        db.query_row(
            "SELECT value FROM plugin_storage WHERE plugin_id = ? AND key = ?",
            [plugin, key],
            |row| row.get(0),
        )
        .ok()
    }
}

pub(crate) fn request(
    method: Method,
    path: &str,
    parameters: &[(&str, &str)],
    query: &[(&str, &str)],
    body: Option<&str>,
) -> Request {
    Request {
        method,
        path: path.into(),
        caller: WitCaller {
            role: Access::Reader,
            reader_id: None,
        },
        path_parameters: parameters
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        query: query
            .iter()
            .map(|(k, v)| ((*k).to_owned(), vec![(*v).to_owned()]))
            .collect(),
        body: body.map(str::to_owned),
    }
}

pub(crate) async fn get(
    running: &Running,
    caller: &Caller,
    path: &str,
    parameters: &[(&str, &str)],
    query: &[(&str, &str)],
) -> Result<String, CallError> {
    get_within(running, caller, path, parameters, query, CALL_TIMEOUT).await
}

pub(crate) async fn get_within(
    running: &Running,
    caller: &Caller,
    path: &str,
    parameters: &[(&str, &str)],
    query: &[(&str, &str)],
    limit: Duration,
) -> Result<String, CallError> {
    let Response { status, body } = running
        .handle(caller, request(Method::Get, path, parameters, query, None), limit)
        .await?;
    Ok(format!("{status} {}", body.unwrap_or_default()))
}

pub(crate) async fn put(running: &Running, caller: &Caller, path: &str, key: &str, body: &str) -> String {
    let answer = running
        .handle(
            caller,
            request(Method::Put, path, &[("key", key)], &[], Some(body)),
            CALL_TIMEOUT,
        )
        .await
        .unwrap();
    format!("{} {}", answer.status, answer.body.unwrap_or_default())
}

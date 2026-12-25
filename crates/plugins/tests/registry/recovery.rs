use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wordperch_plugins::package::sha256;
use wordperch_plugins::registry::{Consent, Failure, Host, Installed, ListingFields, PackageManifest, Registries};
use wordperch_store::{DATABASE_FILE, Store};

use super::{FakeHost, NOW, entry, request, world};

const PLUGIN: &str = "fixture.greeter";
const STAGE: &str = "WORDPERCH_TEST_ACTIVATION_STAGE";
const SOURCE: &str = "WORDPERCH_TEST_ACTIVATION_SOURCE";

struct Disk {
    root: PathBuf,
    stage: String,
}

impl Disk {
    fn pause(&self, stage: &str) {
        if self.stage == stage {
            std::fs::write(self.root.join("paused"), stage).unwrap();
            loop {
                std::thread::park();
            }
        }
    }
}

impl Host for Disk {
    type Info = ();

    fn plugins(&self) -> Vec<Installed> {
        Vec::new()
    }

    fn installed_hash(&self, id: &str) -> Option<String> {
        assert_eq!(id, PLUGIN);
        std::fs::read(self.root.join("installed"))
            .ok()
            .map(|bytes| sha256(&bytes))
    }

    fn listing_problems(&self, listing: &ListingFields<'_>) -> Vec<String> {
        FakeHost::default().listing_problems(listing)
    }

    fn manifest(&self, package: &[u8]) -> Result<PackageManifest, String> {
        self.pause("verified");
        FakeHost::default().manifest(package)
    }

    fn install(
        &self,
        package: Vec<u8>,
        _: Vec<String>,
        _: bool,
        _: Consent,
    ) -> impl Future<Output = Result<(), Failure>> + Send {
        self.pause("journaled");
        let path = self.root.join("installed");
        assert!(!path.exists());
        std::fs::write(path, package).unwrap();
        self.pause("installed");
        std::future::ready(Ok(()))
    }
}

fn records(store: &Store) -> (u32, u32) {
    store
        .read(|db| {
            db.query_row(
                "SELECT (SELECT count(*) FROM server_setting WHERE name='plugin.registry.activating'),
                    (SELECT count(*) FROM plugin_registry_install WHERE plugin_id='fixture.greeter')",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(wordperch_store::StoreError::from)
        })
        .unwrap()
}

async fn interrupt(path: &Path, source: &str, stage: &str) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "recovery::a_killed_install_recovers_once_at_every_commit"])
        .env(STAGE, stage)
        .env(SOURCE, source)
        .current_dir(path)
        .spawn()
        .unwrap();
    let started = Instant::now();
    let paused = path.join("paused");
    while !paused.exists() && started.elapsed() < Duration::from_secs(30) {
        assert!(child.try_wait().unwrap().is_none(), "child exited before {stage}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    assert!(paused.exists(), "child never reached {stage}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_killed_install_recovers_once_at_every_commit() {
    let wanted = request(PLUGIN, "1.0.0", &["storage"]);
    if let Ok(stage) = std::env::var(STAGE) {
        let source = std::env::var(SOURCE).unwrap();
        let root = std::env::current_dir().unwrap();
        let store = Arc::new(Store::open(root.join(DATABASE_FILE)).unwrap());
        let registry = Registries::new(store)
            .unwrap()
            .with_clock(|| NOW)
            .allowing_loopback_http_for_tests();
        let disk = Disk { root, stage };
        registry.install(&source, &wanted, &disk).await.unwrap();
        disk.pause("recorded");
        return;
    }
    for (stage, before, after) in [
        ("verified", (0, 0), (0, 0)),
        ("journaled", (1, 0), (0, 0)),
        ("installed", (1, 0), (0, 1)),
        ("recorded", (0, 1), (0, 1)),
    ] {
        let w = world(vec![entry(PLUGIN, "1.0.0", &["storage"])]);
        let disk = Disk {
            root: w.dir.path().to_path_buf(),
            stage: String::new(),
        };
        interrupt(&disk.root, &w.id, stage).await;
        assert_eq!(records(&w.store), before, "{stage}");
        for _ in 0..2 {
            let registry = Registries::new(Arc::clone(&w.store)).unwrap();
            assert!(registry.install("absent", &wanted, &disk).await.is_err());
            assert_eq!(records(&w.store), after, "{stage}");
            assert_eq!(disk.installed_hash(PLUGIN).is_some(), after.1 == 1);
        }
    }
}

#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::images::{ImageLayout, LayoutFn, MemoryLedger, ProgramSource, RecipeImages};
use wordperch_agents::recipes::ImageRecipe;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::tar::TarEntry;
use wordperch_agents::updates::{BusyFn, HarnessPlan, Helper, ImageUpdates, Outcome};
use wordperch_testkit::engine::FakeEngine;

struct Installed {
    _engine: (tempfile::TempDir, FakeEngine),
    runtime: AgentRuntime,
    images: Arc<RecipeImages>,
    offered: Arc<std::sync::Mutex<Offered>>,
}

#[derive(Clone, Copy)]
struct Offered {
    version: &'static str,
    helper: &'static [u8],
    busy: bool,
    broken: bool,
}

const PROGRAM: &[u8] = b"program";
const HELPER: &str = "dev.wordperch.test.helper";

fn helped_plan(offered: Offered) -> HarnessPlan {
    let helper = sha256(offered.helper);
    let label = helper.clone();
    let layout: LayoutFn = Arc::new(move |bytes: &[u8]| {
        let file = |path: &str, bytes: &[u8]| TarEntry::new(path, Some(bytes.to_vec()), 0o755).map_err(|e| e.0);
        let files = vec![file("bin/stub", bytes)?, file("bin/helper", offered.helper)?];
        let mut layout = ImageLayout::new(files, vec!["/bin/helper".into()]);
        layout.labels.insert(HELPER.into(), label.clone());
        Ok(layout)
    });
    HarnessPlan {
        recipe: ImageRecipe {
            program: "stub".into(),
            version: offered.version.into(),
            sha256: sha256(PROGRAM),
            revision: helper.chars().take(12).collect(),
            base_image: None,
            signed: None,
        },
        source: ProgramSource::Bytes(PROGRAM.to_vec()),
        layout,
        smoke: Arc::new(move |_| {
            let broken = offered.broken.then(|| "it broke".to_owned());
            Box::pin(async move { broken.into_iter().collect() })
        }),
        helper: Arc::new(move || {
            Some(Helper {
                label: HELPER,
                sha256: helper.clone(),
            })
        }),
        unmanaged: false,
    }
}

impl Installed {
    async fn with_the_first_helper() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let engine = FakeEngine::start(dir.path()).unwrap();
        let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
        let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
        let ledger = Arc::new(MemoryLedger::default());
        let installed = Self {
            _engine: (dir, engine),
            images: Arc::new(RecipeImages::new(runtime.clone(), ledger, BTreeSet::new())),
            runtime,
            offered: Arc::new(std::sync::Mutex::new(Offered {
                version: "1.0.0",
                helper: b"first",
                busy: false,
                broken: false,
            })),
        };
        installed.restarted().check_now("stub").await.unwrap();
        assert!(installed.has(b"first").await);
        installed
    }

    fn offer(&self, change: impl Fn(&mut Offered)) {
        change(&mut self.offered.lock().unwrap());
    }

    fn restarted(&self) -> ImageUpdates {
        let (offered, asked) = (Arc::clone(&self.offered), Arc::clone(&self.offered));
        let plans = Arc::new(move || vec![helped_plan(*offered.lock().unwrap())]);
        let busy: BusyFn = Arc::new(move |_| {
            let busy = asked.lock().unwrap().busy;
            Box::pin(async move { busy })
        });
        let clock = Arc::new(SystemTime::now);
        let mut updates = ImageUpdates::new(Arc::clone(&self.images), plans, busy, clock).only_when_allowed();
        updates.retry = Duration::ZERO;
        updates
    }

    async fn has(&self, helper: &[u8]) -> bool {
        let image = self.images.current("stub").await.unwrap();
        let labels = self.runtime.labels(&image).await.unwrap();
        labels.get(HELPER) == Some(&sha256(helper))
    }
}

#[tokio::test]
async fn an_installed_program_gets_the_helper_of_the_server_that_starts() {
    let installed = Installed::with_the_first_helper().await;
    installed.offer(|offered| offered.helper = b"second");
    installed.restarted().mend().await;
    assert!(installed.has(b"second").await);
    let image = installed.images.current("stub").await;
    installed.restarted().mend().await;
    assert_eq!(
        installed.images.current("stub").await,
        image,
        "the same helper changes nothing"
    );
}

#[tokio::test]
async fn a_new_helper_never_brings_a_program_version_nobody_allowed() {
    let installed = Installed::with_the_first_helper().await;
    installed.offer(|offered| {
        offered.version = "2.0.0";
        offered.helper = b"second";
    });
    let updates = installed.restarted();
    updates.mend().await;
    updates.tick().await;
    assert!(installed.has(b"first").await);
    updates.check_now("stub").await.unwrap();
    assert!(installed.has(b"second").await, "the owner's update brings both");
}

#[tokio::test]
async fn a_new_helper_waits_until_nobody_uses_the_program() {
    let installed = Installed::with_the_first_helper().await;
    installed.offer(|offered| {
        offered.helper = b"second";
        offered.busy = true;
    });
    let updates = installed.restarted();
    updates.mend().await;
    assert_eq!(updates.last()["stub"].outcome, Outcome::WaitingForIdle);
    assert!(installed.has(b"first").await);
    installed.offer(|offered| offered.busy = false);
    updates.tick().await;
    assert!(installed.has(b"second").await);
}

#[tokio::test]
async fn a_new_helper_that_fails_its_check_leaves_the_working_image() {
    let installed = Installed::with_the_first_helper().await;
    installed.offer(|offered| {
        offered.helper = b"second";
        offered.broken = true;
    });
    let updates = installed.restarted();
    updates.mend().await;
    assert_eq!(updates.last()["stub"].outcome, Outcome::Failed);
    assert!(installed.has(b"first").await);
}

#[tokio::test]
async fn an_owner_who_went_back_keeps_the_helper_they_went_back_to() {
    let installed = Installed::with_the_first_helper().await;
    installed.offer(|offered| offered.helper = b"second");
    installed.restarted().mend().await;
    installed.images.rollback("stub").await.unwrap();
    installed.restarted().mend().await;
    assert!(installed.has(b"first").await);
}

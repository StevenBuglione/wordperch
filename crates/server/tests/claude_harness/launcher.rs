use std::collections::BTreeSet;

use wordperch_agents::images::{MemoryLedger, RecipeImages};
use wordperch_agents::updates::{BusyFn, HarnessPlan, ImageUpdates};

use super::image::{elf, file};
use crate::*;

struct Installed {
    world: World,
    files: tempfile::TempDir,
    images: Arc<RecipeImages>,
}

impl Installed {
    async fn with(launcher: &'static [u8]) -> Self {
        let world = world().await;
        let files = tempfile::tempdir().unwrap();
        file(files.path(), "claude", &elf("/lib64/ld-linux-x86-64.so.2"), 0o755);
        file(files.path(), "ca.pem", b"synthetic trust store", 0o644);
        for name in ["ld-linux-x86-64.so.2"]
            .iter()
            .chain(wordperch_agents::libraries::LIBRARIES.iter())
        {
            file(files.path(), name, b"synthetic library", 0o755);
        }
        let ledger = Arc::new(MemoryLedger::default());
        let images = Arc::new(RecipeImages::new(world.runtime.clone(), ledger, BTreeSet::new()));
        let installed = Self { world, files, images };
        installed.server_with(launcher).check_now("claude").await.unwrap();
        assert_eq!(installed.launcher().await, hex(&sha2::Sha256::digest(launcher)));
        installed
    }

    fn plan(&self, launcher: &'static [u8]) -> HarnessPlan {
        let folder = self.files.path().to_owned();
        let published = std::fs::read(folder.join("claude")).unwrap();
        let env: wordperch_agents::host::Env = Arc::new(move |name| {
            let file = match name {
                "WORDPERCH_CLAUDE_PROGRAM" => folder.join("claude"),
                "WORDPERCH_CLAUDE_GLIBC" => folder.clone(),
                "WORDPERCH_CLAUDE_TRUST_STORE" => folder.join("ca.pem"),
                _ => return None,
            };
            Some(file.display().to_string())
        });
        let hosting = wordperch_agents::host::Hosting {
            prepare: Arc::clone(&self.world.hosting.prepare),
            proxy: Arc::clone(&self.world.hosting.proxy),
            recipes: Arc::new(wordperch_agents::recipes::book::Recipes::only_bundled()),
        };
        let mut plan = claude::plan_with(
            &self.world.runtime,
            &env,
            &hosting,
            &BTreeMap::from([(VERSION.to_owned(), hex(&sha2::Sha256::digest(&published)))]),
            Arc::new(|| Ok(launcher.to_vec())),
            Arc::clone(&self.world.hosting.harnesses),
        )
        .unwrap();
        plan.smoke = Arc::new(|_| Box::pin(async { Vec::new() }));
        plan
    }

    fn server_with(&self, launcher: &'static [u8]) -> ImageUpdates {
        let plan = self.plan(launcher);
        let plans = Arc::new(move || vec![plan.clone()]);
        let busy: BusyFn = Arc::new(|_| Box::pin(async { false }));
        let clock = Arc::new(std::time::SystemTime::now);
        ImageUpdates::new(Arc::clone(&self.images), plans, busy, clock).only_when_allowed()
    }

    async fn launcher(&self) -> String {
        let image = self.images.current("claude").await.unwrap();
        let labels = self.world.runtime.labels(&image).await.unwrap();
        labels.get(claude::LAUNCH_LABEL).unwrap().clone()
    }
}

#[tokio::test]
async fn an_installed_claude_gets_the_launcher_of_the_server_that_starts() {
    let (older, newer): (&[u8], &[u8]) = (b"older launcher", b"newer launcher");
    let installed = Installed::with(older).await;
    assert_eq!(
        installed.plan(older).recipe,
        installed.plan(newer).recipe,
        "only the launcher tells the two images apart"
    );
    installed.server_with(newer).mend().await;
    assert_eq!(installed.launcher().await, hex(&sha2::Sha256::digest(newer)));
}

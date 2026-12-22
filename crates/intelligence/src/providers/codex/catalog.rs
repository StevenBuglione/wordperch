use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;
use wordperch_agents::images::ImageFacts;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_harness_api::Model;

use super::{CodexContainers, Inner, MAX_MODELS, PROVIDER, image, lock};
use crate::harness;

const AGAIN: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(20);
const BUNDLED: [&str; 3] = ["debug", "models", "--bundled"];

struct Asked {
    image: String,
    found: bool,
    at: Instant,
}

#[derive(Default)]
pub(super) struct Bundled {
    asked: tokio::sync::Mutex<Option<Asked>>,
    models: Mutex<Vec<Model>>,
}

impl Inner {
    pub(super) fn choices(&self, reader: &str) -> Vec<Model> {
        let own = lock(&self.listed).get(reader).cloned();
        own.unwrap_or_else(|| lock(&self.bundled.models).clone())
    }

    pub(super) async fn learn(&self) {
        let Some(runtime) = self.hosting.runtime.clone() else {
            return;
        };
        let Ok(facts) = self.hosting.verified(PROVIDER).await else {
            return;
        };
        let mut asked = self.bundled.asked.lock().await;
        let known = |asked: &Asked| asked.image == facts.image && (asked.found || asked.at.elapsed() < AGAIN);
        if asked.as_ref().is_some_and(known) {
            return;
        }
        let models = tokio::time::timeout(PATIENCE, self.printed(runtime, &facts))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        *asked = Some(Asked {
            image: facts.image,
            found: !models.is_empty(),
            at: Instant::now(),
        });
        if !models.is_empty() {
            *lock(&self.bundled.models) = models;
        }
    }

    async fn printed(&self, runtime: AgentRuntime, facts: &ImageFacts) -> Option<Vec<Model>> {
        let prepare = self.hosting.prepare().await.ok()?;
        let proxy = Arc::clone(&self.hosting.proxy);
        let containers = CodexContainers::new(runtime, &facts.image, &prepare, proxy).ok()?;
        let owner = format!("models-{}", wordperch_store::uuid().ok()?);
        let printed = image::printed(&containers, &owner, &BUNDLED, MAX_MODELS).await;
        drop(containers.remove_volume(&owner).await);
        let harness = self.harness().await.ok()?;
        Some(harness::models(&harness, printed.ok()?).await)
    }
}

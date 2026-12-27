use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;
use wordperch_core::language::Language;
use wordperch_harness_api::Model;
use wordperch_providers_api::terms::claude_model;

use super::containers::{Program, Step};
use super::{ClaudeModel, Inner};
use crate::harness;
use crate::lines;

const AGAIN: Duration = Duration::from_secs(60);
const KEPT: Duration = Duration::from_hours(12);
const PATIENCE: Duration = Duration::from_secs(20);
const MOST: usize = 1 << 20;
const ASK: &str = "{\"type\":\"control_request\",\"request_id\":\"1\",\"request\":{\"subtype\":\"initialize\"}}\n";
const ARGUMENTS: [&str; 20] = [
    "--print",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--tools",
    "",
    "--strict-mcp-config",
    "--mcp-config",
    "{\"mcpServers\":{}}",
    "--setting-sources",
    "",
    "--settings",
    "{\"disableAllHooks\":true}",
    "--safe-mode",
    "--disable-slash-commands",
    "--no-session-persistence",
    "--no-chrome",
    "--permission-mode=dontAsk",
];

#[derive(Clone)]
struct Found {
    image: String,
    models: Vec<Model>,
    at: Instant,
}

impl Found {
    fn holds(&self, image: &str) -> bool {
        let keep = if self.models.is_empty() { AGAIN } else { KEPT };
        self.image == image && self.at.elapsed() < keep
    }
}

#[derive(Default)]
pub(super) struct Listed {
    asking: tokio::sync::Mutex<()>,
    found: Mutex<HashMap<String, Found>>,
}

impl Listed {
    fn found(&self) -> MutexGuard<'_, HashMap<String, Found>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn forget(&self, reader: &str) {
        self.found().remove(reader);
    }
}

fn usual() -> Vec<Model> {
    ClaudeModel::ALL
        .into_iter()
        .map(|model| Model {
            id: model.alias().to_owned(),
            label: model.label().to_owned(),
            about: claude_model(model.alias(), Language::English).map(str::to_owned),
            context: None,
            reasoning: true,
            images: false,
        })
        .collect()
}

async fn printed(program: &Program) -> Option<String> {
    let arguments = ARGUMENTS.map(str::to_owned);
    let run = program.start(Step::Models, &arguments).await.ok()?;
    let process = Arc::clone(run.process());
    let said = async {
        let stdout = process.stdout()?;
        process.write(ASK.as_bytes()).await.ok()?;
        process.close_input().await;
        let said = lines::all(stdout, MOST).await;
        run.wait().await;
        String::from_utf8(said).ok()
    };
    let said = tokio::time::timeout(PATIENCE, said).await.ok().flatten();
    run.close().await;
    said
}

impl Inner {
    pub(super) fn choices(&self, reader: &str) -> Vec<Model> {
        let own = self.listed.found().get(reader).map(|found| found.models.clone());
        own.filter(|models| !models.is_empty()).unwrap_or_else(usual)
    }

    pub(super) async fn learn(&self, reader: &str) {
        let _asking = self.listed.asking.lock().await;
        let Ok(facts) = self.hosting.verified(super::PROVIDER).await else {
            return;
        };
        if self
            .listed
            .found()
            .get(reader)
            .is_some_and(|found| found.holds(&facts.image))
        {
            return;
        }
        let Ok(Some(program)) = self.session(reader, false).await else {
            return;
        };
        let models = match printed(&program).await {
            Some(said) => harness::models(&program.harness, said).await,
            None => Vec::new(),
        };
        let found = Found {
            image: facts.image,
            models,
            at: Instant::now(),
        };
        self.listed.found().insert(reader.to_owned(), found);
    }
}

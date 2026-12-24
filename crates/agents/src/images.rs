use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::cache::Supply;
use crate::progress::{Cancelled, Install, Phase};
use crate::recipes::ImageRecipe;
use crate::recipes::book::SignedRecipe;
use crate::runtime::{AgentRuntime, CLAIMED, ImageBuild, Released};
use crate::sandbox::AGENT_USER;
use crate::supervisor::BoxFuture;
use crate::tar::TarEntry;

mod standing;

pub const PROGRAM_LABEL: &str = "dev.wordperch.harness";
pub const VERSION_LABEL: &str = "dev.wordperch.harness.version";
pub const REVISION_LABEL: &str = "dev.wordperch.harness.revision";
pub const SHA256_LABEL: &str = "dev.wordperch.harness.sha256";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageFacts {
    pub image: String,
    pub program: String,
    pub version: String,
    pub revision: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed: Option<SignedRecipe>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub current: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub facts: IndexMap<String, ImageFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
}

impl LedgerEntry {
    pub fn running(&self) -> Option<&ImageFacts> {
        self.facts.get(&self.current)
    }

    fn holds(&self, image: &str) -> bool {
        self.current == image || self.previous.as_deref() == Some(image)
    }
}

pub trait ImageLedger: Send + Sync {
    fn get(&self, program: &str) -> Option<LedgerEntry>;
    fn put(&self, program: &str, entry: LedgerEntry) -> Result<(), Error>;
    fn remove(&self, program: &str) -> Result<(), Error>;
}

#[derive(Debug, Default)]
pub struct MemoryLedger(Mutex<BTreeMap<String, LedgerEntry>>);

impl ImageLedger for MemoryLedger {
    fn get(&self, program: &str) -> Option<LedgerEntry> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(program)
            .cloned()
    }

    fn put(&self, program: &str, entry: LedgerEntry) -> Result<(), Error> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(program.to_owned(), entry);
        Ok(())
    }

    fn remove(&self, program: &str) -> Result<(), Error> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(program);
        Ok(())
    }
}

#[derive(Debug)]
pub struct FileLedger {
    file: PathBuf,
    lock: Mutex<()>,
}

impl FileLedger {
    pub fn new(file: &Path) -> Self {
        Self {
            file: file.to_owned(),
            lock: Mutex::new(()),
        }
    }

    fn read(&self) -> Result<serde_json::Map<String, serde_json::Value>, Error> {
        let Ok(meta) = std::fs::symlink_metadata(&self.file) else {
            return Ok(serde_json::Map::new());
        };
        if !meta.is_file() {
            return Err(Error::refused("the image ledger must be a regular file"));
        }
        let text = std::fs::read_to_string(&self.file).map_err(|e| Error::refused(e.to_string()))?;
        serde_json::from_str(&text).map_err(|e| Error::refused(e.to_string()))
    }

    pub fn programs(&self) -> Vec<String> {
        let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let entries = self.read().unwrap_or_default();
        entries.into_iter().map(|(program, _)| program).collect()
    }
}

impl ImageLedger for FileLedger {
    fn get(&self, program: &str) -> Option<LedgerEntry> {
        let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        serde_json::from_value(self.read().ok()?.get(program)?.clone()).ok()
    }

    fn put(&self, program: &str, entry: LedgerEntry) -> Result<(), Error> {
        let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut all = self.read()?;
        let value = serde_json::to_value(&entry).map_err(|e| Error::refused(e.to_string()))?;
        all.insert(program.to_owned(), value);
        let mut next = serde_json::Map::new();
        for (name, value) in all {
            let entry: LedgerEntry = serde_json::from_value(value).map_err(|e| Error::refused(e.to_string()))?;
            next.insert(
                name,
                serde_json::to_value(entry).map_err(|e| Error::refused(e.to_string()))?,
            );
        }
        crate::files::replace(&self.file, serde_json::Value::Object(next).to_string().as_bytes())
    }

    fn remove(&self, program: &str) -> Result<(), Error> {
        let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut all = self.read()?;
        if all.remove(program).is_none() {
            return Ok(());
        }
        crate::files::replace(&self.file, serde_json::Value::Object(all).to_string().as_bytes())
    }
}

#[derive(Debug, Clone)]
pub struct ImageLayout {
    pub files: Vec<TarEntry>,
    pub entrypoint: Vec<String>,
    pub labels: BTreeMap<String, String>,
    pub user: String,
}

impl ImageLayout {
    pub fn new(files: Vec<TarEntry>, entrypoint: Vec<String>) -> Self {
        Self {
            files,
            entrypoint,
            labels: BTreeMap::new(),
            user: AGENT_USER.to_owned(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProgramSource {
    Local(PathBuf),
    Bytes(Vec<u8>),
    Supplied(Supply),
    Refused(String),
}

impl ProgramSource {
    async fn fetch(&self, install: &Install) -> Result<Vec<u8>, String> {
        match self {
            Self::Local(path) => {
                let real = tokio::fs::canonicalize(path).await.map_err(|e| e.to_string())?;
                tokio::fs::read(real).await.map_err(|e| e.to_string())
            }
            Self::Bytes(bytes) => Ok(bytes.clone()),
            Self::Supplied(supply) => supply.fetch(install).await,
            Self::Refused(reason) => Err(reason.clone()),
        }
    }
}

pub type LayoutFn = Arc<dyn Fn(&[u8]) -> Result<ImageLayout, String> + Send + Sync>;
pub type TrustsFn = Arc<dyn Fn(&SignedRecipe) -> bool + Send + Sync>;
pub type SmokeFn = Arc<dyn Fn(String) -> BoxFuture<Vec<String>> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageUpdate {
    Updated { image: String, previous: Option<String> },
    Unchanged { image: String },
    Failed { reasons: Vec<String>, kept: Option<String> },
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageReport {
    pub facts: Option<ImageFacts>,
    pub image: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramImages {
    pub current: Option<ImageReport>,
    pub previous: Option<ImageReport>,
}

pub struct RecipeImages {
    runtime: AgentRuntime,
    ledger: Arc<dyn ImageLedger>,
    approved_bases: BTreeSet<String>,
    trusts: TrustsFn,
    tidies: bool,
}

impl std::fmt::Debug for RecipeImages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecipeImages")
    }
}

fn facts(recipe: &ImageRecipe, image: &str) -> ImageFacts {
    ImageFacts {
        image: image.to_owned(),
        program: recipe.program.clone(),
        version: recipe.version.clone(),
        revision: recipe.revision.clone(),
        sha256: recipe.sha256.clone(),
        signed: recipe.signed.clone(),
    }
}

fn short(error: &str) -> String {
    crate::take(error, 200)
}

impl RecipeImages {
    pub fn new(runtime: AgentRuntime, ledger: Arc<dyn ImageLedger>, approved_bases: BTreeSet<String>) -> Self {
        Self {
            runtime,
            ledger,
            approved_bases,
            trusts: Arc::new(|_| false),
            tidies: true,
        }
    }

    #[must_use]
    pub fn sharing_the_engine(mut self) -> Self {
        self.tidies = false;
        self
    }

    #[must_use]
    pub fn trusting(mut self, trusts: TrustsFn) -> Self {
        self.trusts = trusts;
        self
    }

    pub fn held(&self, program: &str) -> Option<String> {
        self.ledger.get(program)?.held
    }

    pub async fn current(&self, program: &str) -> Option<String> {
        let entry = self.ledger.get(program)?;
        let facts = entry.facts.get(&entry.current);
        self.verify(&entry.current, program, facts)
            .await
            .is_none()
            .then_some(entry.current)
    }

    pub async fn verified(&self, program: &str) -> Result<String, Error> {
        let entry = self
            .ledger
            .get(program)
            .ok_or_else(|| Error::refused(format!("There is no image of {program} yet")))?;
        if let Some(problem) = self
            .verify(&entry.current, program, entry.facts.get(&entry.current))
            .await
        {
            return Err(Error::refused(problem));
        }
        Ok(entry.current)
    }

    pub async fn describe(&self, program: &str) -> ProgramImages {
        let Some(entry) = self.ledger.get(program) else {
            return ProgramImages::default();
        };
        let mut reports = Vec::new();
        for image in [Some(&entry.current), entry.previous.as_ref()] {
            reports.push(match image {
                Some(image) => {
                    let facts = entry.facts.get(image);
                    let verified = self.verify(image, program, facts).await.is_none();
                    Some(ImageReport {
                        facts: facts.cloned(),
                        image: image.clone(),
                        verified,
                    })
                }
                None => None,
            });
        }
        let previous = reports.pop().flatten();
        ProgramImages {
            current: reports.pop().flatten(),
            previous,
        }
    }

    pub async fn update(
        &self,
        recipe: &ImageRecipe,
        source: &ProgramSource,
        layout: &LayoutFn,
        smoke: &SmokeFn,
    ) -> ImageUpdate {
        self.install(recipe, source, layout, smoke, &Install::unwatched()).await
    }

    pub async fn install(
        &self,
        recipe: &ImageRecipe,
        source: &ProgramSource,
        layout: &LayoutFn,
        smoke: &SmokeFn,
        install: &Install,
    ) -> ImageUpdate {
        let entry = self.ledger.get(&recipe.program);
        let working = match &entry {
            Some(e)
                if self
                    .verify(&e.current, &recipe.program, e.facts.get(&e.current))
                    .await
                    .is_none() =>
            {
                Some(e.current.clone())
            }
            _ => None,
        };
        let failed = |reason: String| ImageUpdate::Failed {
            reasons: vec![reason],
            kept: working.clone(),
        };
        if recipe
            .base_image
            .as_ref()
            .is_some_and(|b| !self.approved_bases.contains(b))
        {
            return failed("The recipe's base image is not on the approved list".into());
        }
        let program = match install.unless_cancelled(source.fetch(install)).await {
            Ok(Ok(bytes)) => bytes,
            Ok(Err(e)) => return failed(format!("The program could not be fetched: {}", short(&e))),
            Err(Cancelled) => return ImageUpdate::Cancelled,
        };
        install.reach(Phase::Building);
        let candidate = match self.build(recipe, &program, layout).await {
            Ok(image) => image,
            Err(reason) => return failed(reason),
        };
        if Some(&candidate) == working.as_ref() {
            self.follow(recipe, entry);
            return ImageUpdate::Unchanged { image: candidate };
        }
        install.reach(Phase::Checking);
        let problems = if install.cancelled() {
            Vec::new()
        } else {
            smoke(candidate.clone()).await
        };
        if install.cancelled() || !problems.is_empty() {
            if entry.as_ref().is_none_or(|entry| !entry.holds(&candidate)) {
                self.discard(&candidate).await;
            }
            return if install.cancelled() {
                ImageUpdate::Cancelled
            } else {
                ImageUpdate::Failed {
                    reasons: problems,
                    kept: working,
                }
            };
        }
        let before = working
            .clone()
            .or_else(|| self.left_by_its_plugin(entry.as_ref(), &candidate));
        self.record(recipe, &candidate, before.as_ref(), entry.as_ref())
            .await
            .unwrap_or_else(|reason| ImageUpdate::Failed {
                reasons: vec![reason],
                kept: working.clone(),
            })
    }

    async fn build(&self, recipe: &ImageRecipe, program: &[u8], layout: &LayoutFn) -> Result<String, String> {
        if !wordperch_artifacts::checksum::matches(program, &recipe.sha256) {
            return Err("The program does not match the recipe's checksum".into());
        }
        let unbuilt = |e: &str| format!("The image could not be built: {}", short(e));
        let plan = layout(program).map_err(|e| unbuilt(&e))?;
        let mut labels = plan.labels.clone();
        labels.insert(PROGRAM_LABEL.into(), recipe.program.clone());
        labels.insert(VERSION_LABEL.into(), recipe.version.clone());
        labels.insert(REVISION_LABEL.into(), recipe.revision.clone());
        labels.insert(SHA256_LABEL.into(), recipe.sha256.clone());
        labels.insert(CLAIMED.into(), "1".into());
        let from = recipe.base_image.clone().unwrap_or_else(|| "scratch".into());
        let image = self
            .runtime
            .build_image(ImageBuild {
                tag: &recipe.tag(),
                files: &plan.files,
                user: &plan.user,
                entrypoint: &plan.entrypoint,
                labels: &labels,
                from: &from,
            })
            .await
            .map_err(|e| unbuilt(e.message()))?;
        if self.tidies {
            self.runtime.claim(&image).await.map_err(|e| unbuilt(e.message()))?;
        }
        Ok(image)
    }

    fn follow(&self, recipe: &ImageRecipe, entry: Option<LedgerEntry>) {
        let Some(mut entry) = entry else { return };
        let facts = facts(recipe, &entry.current);
        if entry.held.is_none() && entry.running() == Some(&facts) {
            return;
        }
        entry.held = None;
        entry.facts.insert(entry.current.clone(), facts);
        if let Err(problem) = self.ledger.put(&recipe.program, entry) {
            tracing::warn!(problem = problem.message(), "the image's recipe could not be recorded");
        }
    }

    async fn record(
        &self,
        recipe: &ImageRecipe,
        candidate: &str,
        working: Option<&String>,
        entry: Option<&LedgerEntry>,
    ) -> Result<ImageUpdate, String> {
        let mut kept = IndexMap::from([(candidate.to_owned(), facts(recipe, candidate))]);
        if let Some(old) = working.and_then(|w| entry?.facts.get(w)) {
            kept.insert(old.image.clone(), old.clone());
        }
        let next = LedgerEntry {
            current: candidate.to_owned(),
            previous: working.cloned(),
            facts: kept,
            held: None,
        };
        self.ledger
            .put(&recipe.program, next)
            .map_err(|e| e.message().to_owned())?;
        let keep: Vec<&str> = [Some(candidate), working.map(String::as_str)]
            .into_iter()
            .flatten()
            .collect();
        self.prune(&recipe.program, &keep).await;
        Ok(ImageUpdate::Updated {
            image: candidate.to_owned(),
            previous: working.cloned(),
        })
    }

    pub async fn rollback(&self, program: &str) -> Result<String, Error> {
        let entry = self
            .ledger
            .get(program)
            .ok_or_else(|| Error::refused(format!("There is no image of {program} to roll back")))?;
        let previous = entry
            .previous
            .clone()
            .ok_or_else(|| Error::refused(format!("There is no earlier image of {program} to go back to")))?;
        if let Some(problem) = self.verify(&previous, program, entry.facts.get(&previous)).await {
            let mut lowered = problem.chars();
            let first = lowered
                .next()
                .map_or_else(String::new, |c| c.to_lowercase().to_string());
            return Err(Error::refused(format!(
                "The previous image of {program} can't be used: {first}{}",
                lowered.as_str()
            )));
        }
        let held = entry.running().map(|facts| facts.revision.clone());
        let next = LedgerEntry {
            held,
            current: previous.clone(),
            previous: Some(entry.current),
            facts: entry.facts,
        };
        self.ledger.put(program, next)?;
        Ok(previous)
    }

    pub async fn forget(&self, program: &str) -> Result<(), Error> {
        self.ledger.remove(program)?;
        self.prune(program, &[]).await;
        Ok(())
    }

    async fn discard(&self, image: &str) {
        if !self.tidies {
            return;
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while matches!(self.runtime.release(image).await, Ok(Released::Busy)) && tokio::time::Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    async fn verify(&self, image: &str, program: &str, facts: Option<&ImageFacts>) -> Option<String> {
        let labels = match self.runtime.image(image).await {
            Ok(id) if id != image => return Some("The image on the engine is not the one recorded".into()),
            Ok(_) => match self.runtime.labels(image).await {
                Ok(labels) => labels,
                Err(_) => return Some("The image is no longer on this server".into()),
            },
            Err(_) => return Some("The image is no longer on this server".into()),
        };
        if labels.get(PROGRAM_LABEL).map(String::as_str) != Some(program) {
            return Some(format!("The image is not labelled as {program}"));
        }
        let facts = facts?;
        if facts.signed.as_ref().is_some_and(|signed| !(self.trusts)(signed)) {
            return Some("The image was built from a recipe this server no longer trusts".into());
        }
        let expected = [
            (VERSION_LABEL, &facts.version),
            (REVISION_LABEL, &facts.revision),
            (SHA256_LABEL, &facts.sha256),
        ];
        if expected.iter().all(|(label, value)| labels.get(*label) == Some(*value)) {
            None
        } else {
            Some("The image's labels don't match what it was built from".into())
        }
    }

    async fn prune(&self, program: &str, keep: &[&str]) {
        if !self.tidies {
            return;
        }
        for image in self.runtime.images(PROGRAM_LABEL, program).await.unwrap_or_default() {
            if keep.contains(&image.as_str()) {
                continue;
            }
            if let Ok(Released::MaybeUsedElsewhere) = self.runtime.release(&image).await {
                tracing::info!(
                    program,
                    image,
                    "an image built by an earlier WordPerch was kept: another WordPerch server may still use it"
                );
            }
        }
    }
}

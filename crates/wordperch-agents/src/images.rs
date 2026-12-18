//! Agent images built from recipes (Kotlin `RecipeImages.kt`, #177). Every image is built locally through
//! [`AgentRuntime::build_image`], `FROM scratch` or from an approved base already on the engine; nothing is pulled.
//! A candidate replaces the working image only after its bytes match the recipe and it passes the smoke test. Each
//! image is recorded by its content-addressed id with what it was built from, in the ledger
//! `<state>/agent-images.json` (the same file, in the same format, as the Kotlin server's).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::recipes::ImageRecipe;
use crate::runtime::AgentRuntime;
use crate::sandbox::AGENT_USER;
use crate::supervisor::BoxFuture;
use crate::tar::TarEntry;

pub const PROGRAM_LABEL: &str = "dev.wordperch.harness";
pub const VERSION_LABEL: &str = "dev.wordperch.harness.version";
pub const REVISION_LABEL: &str = "dev.wordperch.harness.revision";
pub const SHA256_LABEL: &str = "dev.wordperch.harness.sha256";

/// What an image was built from, recorded when it was built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageFacts {
    pub image: String,
    pub program: String,
    pub version: String,
    pub revision: String,
    pub sha256: String,
}

/// Which image a program runs, the one before it for rollback, and their build records by image id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub current: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// In Kotlin's order: the new image's record first.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub facts: IndexMap<String, ImageFacts>,
}

pub trait ImageLedger: Send + Sync {
    fn get(&self, program: &str) -> Option<LedgerEntry>;
    fn put(&self, program: &str, entry: LedgerEntry) -> Result<(), Error>;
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
}

/// The ledger as one private JSON file, replaced atomically on every change. Entries keep the file's order and new
/// programs go last, as Kotlin's `LinkedHashMap` does.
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
}

impl ImageLedger for FileLedger {
    fn get(&self, program: &str) -> Option<LedgerEntry> {
        let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        serde_json::from_value(self.read().ok()?.get(program)?.clone()).ok()
    }

    fn put(&self, program: &str, entry: LedgerEntry) -> Result<(), Error> {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt as _;
        let _guard = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut all = self.read()?;
        let value = serde_json::to_value(&entry).map_err(|e| Error::refused(e.to_string()))?;
        all.insert(program.to_owned(), value);
        // Re-encode each entry so unknown keys from a newer file are dropped, as kotlinx does.
        let mut next = serde_json::Map::new();
        for (name, value) in all {
            let entry: LedgerEntry = serde_json::from_value(value).map_err(|e| Error::refused(e.to_string()))?;
            next.insert(
                name,
                serde_json::to_value(entry).map_err(|e| Error::refused(e.to_string()))?,
            );
        }
        let folder = self.file.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(folder).map_err(|e| Error::refused(e.to_string()))?;
        let temporary = folder.join(format!(".images{}.json", crate::hex(&random())));
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|e| Error::refused(e.to_string()))?;
        let text = serde_json::Value::Object(next).to_string();
        out.write_all(text.as_bytes())
            .map_err(|e| Error::refused(e.to_string()))?;
        drop(out);
        std::fs::rename(&temporary, &self.file).map_err(|e| Error::refused(e.to_string()))
    }
}

fn random() -> [u8; 8] {
    let mut bytes = [0u8; 8];
    let _ = getrandom::fill(&mut bytes);
    bytes
}

/// The files around the program, how to start it and any labels of the program's own.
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

/// Where a program's bytes come from: a program already on this server, or a refusal saying why it waits.
#[derive(Debug, Clone)]
pub enum ProgramSource {
    Local(PathBuf),
    Bytes(Vec<u8>),
    Refused(String),
}

impl ProgramSource {
    async fn fetch(&self) -> Result<Vec<u8>, String> {
        match self {
            Self::Local(path) => {
                let real = tokio::fs::canonicalize(path).await.map_err(|e| e.to_string())?;
                tokio::fs::read(real).await.map_err(|e| e.to_string())
            }
            Self::Bytes(bytes) => Ok(bytes.clone()),
            Self::Refused(reason) => Err(reason.clone()),
        }
    }
}

/// The files around the program, from its bytes; an error says why they are not available here.
pub type LayoutFn = Arc<dyn Fn(&[u8]) -> Result<ImageLayout, String> + Send + Sync>;
/// The qualification a candidate image must pass: what failed, or nothing.
pub type SmokeFn = Arc<dyn Fn(String) -> BoxFuture<Vec<String>> + Send + Sync>;

/// What an update did. A failed update never touches the working image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageUpdate {
    Updated { image: String, previous: Option<String> },
    Unchanged { image: String },
    Failed { reasons: Vec<String>, kept: Option<String> },
}

/// One image as the owner sees it.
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

/// Builds, verifies, updates and rolls back agent images from recipes (Kotlin `RecipeImages`).
pub struct RecipeImages {
    runtime: AgentRuntime,
    ledger: Arc<dyn ImageLedger>,
    approved_bases: BTreeSet<String>,
}

impl std::fmt::Debug for RecipeImages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecipeImages")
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
        }
    }

    /// The image `program` runs now, only while it still matches its build record.
    pub async fn current(&self, program: &str) -> Option<String> {
        let entry = self.ledger.get(program)?;
        let facts = entry.facts.get(&entry.current);
        self.verify(&entry.current, program, facts)
            .await
            .is_none()
            .then_some(entry.current)
    }

    /// The image to start `program` from, checked just before use; refused with the reason otherwise.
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

    /// The current and previous image of `program`, for the owner.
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

    /// Builds the recipe's image if it changed, checks it and switches to it only when it passes.
    pub async fn update(
        &self,
        recipe: &ImageRecipe,
        source: &ProgramSource,
        layout: &LayoutFn,
        smoke: &SmokeFn,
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
        let program = match source.fetch().await {
            Ok(bytes) => bytes,
            Err(e) => return failed(format!("The program could not be fetched: {}", short(&e))),
        };
        if crate::sha256(&program) != recipe.sha256 {
            return failed("The program does not match the recipe's SHA-256".into());
        }
        let plan = match layout(&program) {
            Ok(plan) => plan,
            Err(e) => return failed(format!("The image could not be built: {}", short(&e))),
        };
        let mut labels = plan.labels.clone();
        labels.insert(PROGRAM_LABEL.into(), recipe.program.clone());
        labels.insert(VERSION_LABEL.into(), recipe.version.clone());
        labels.insert(REVISION_LABEL.into(), recipe.revision.clone());
        labels.insert(SHA256_LABEL.into(), recipe.sha256.clone());
        let from = recipe.base_image.clone().unwrap_or_else(|| "scratch".into());
        let built = self
            .runtime
            .build_image(&recipe.tag(), &plan.files, &plan.user, &plan.entrypoint, &labels, &from)
            .await;
        let candidate = match built {
            Ok(image) => image,
            Err(e) => return failed(format!("The image could not be built: {}", short(e.message()))),
        };
        if Some(&candidate) == working.as_ref() {
            return ImageUpdate::Unchanged { image: candidate };
        }
        let problems = smoke(candidate.clone()).await;
        if !problems.is_empty() {
            if entry.as_ref().and_then(|e| e.previous.as_ref()) != Some(&candidate) {
                self.discard(&candidate).await;
            }
            return ImageUpdate::Failed {
                reasons: problems,
                kept: working,
            };
        }
        self.record(recipe, &candidate, working.as_ref(), entry.as_ref())
            .await
            .unwrap_or_else(|reason| ImageUpdate::Failed {
                reasons: vec![reason],
                kept: working.clone(),
            })
    }

    async fn record(
        &self,
        recipe: &ImageRecipe,
        candidate: &str,
        working: Option<&String>,
        entry: Option<&LedgerEntry>,
    ) -> Result<ImageUpdate, String> {
        let facts = ImageFacts {
            image: candidate.to_owned(),
            program: recipe.program.clone(),
            version: recipe.version.clone(),
            revision: recipe.revision.clone(),
            sha256: recipe.sha256.clone(),
        };
        let mut kept = IndexMap::from([(candidate.to_owned(), facts)]);
        if let Some(old) = working.and_then(|w| entry?.facts.get(w)) {
            kept.insert(old.image.clone(), old.clone());
        }
        let next = LedgerEntry {
            current: candidate.to_owned(),
            previous: working.cloned(),
            facts: kept,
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

    /// Switches `program` back to its previous image, verified first; the image it ran becomes the previous one.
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
        let next = LedgerEntry {
            current: previous.clone(),
            previous: Some(entry.current),
            facts: entry.facts,
        };
        self.ledger.put(program, next)?;
        Ok(previous)
    }

    /// Removes a failed candidate, trying for ten seconds while its smoke-test container lets go of it.
    async fn discard(&self, image: &str) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while !self.runtime.remove_image(image).await.unwrap_or(true) && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    /// `None` when `image` is still the image recorded in `facts`; otherwise what is wrong with it.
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

    /// Removes the program's other images. One still used by a container stays until the next update.
    async fn prune(&self, program: &str, keep: &[&str]) {
        for image in self.runtime.images(PROGRAM_LABEL, program).await.unwrap_or_default() {
            if !keep.contains(&image.as_str()) {
                let _ = self.runtime.remove_image(&image).await;
            }
        }
    }
}

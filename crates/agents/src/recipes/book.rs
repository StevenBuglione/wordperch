use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use wordperch_artifacts::registry::Registry;
use wordperch_artifacts::signing::{self, Keys};

use super::document::{Addresses, Document, Limits};
use super::programs::{PROGRAMS, Program};
use super::supplied::{Supplied, SuppliedFn, plugin_key};
use super::supply::Approval;
use super::{Declaration, HarnessRecipe, ImageRecipe, bundled};
use crate::Refused;
use crate::cache::ProgramCache;

pub const WORDPERCH_VERSION: &str = include_str!("../../../../VERSION");
pub const NOT_REVIEWED: &str =
    "WordPerch hasn't reviewed this recipe. To use it, turn on Developer plugins under Plugins, Custom plugins";
const FILE: &str = "agent-recipes.json";
const MAX_KEYS: usize = 5;

pub type AllowFn = Arc<dyn Fn() -> bool + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Bundled,
    WordPerchKey(String),
    OwnerKey(String),
    Plugin { key: String, reviewed: bool },
}

impl Origin {
    pub const fn reviewed(&self) -> bool {
        match self {
            Self::Bundled | Self::WordPerchKey(_) => true,
            Self::OwnerKey(_) => false,
            Self::Plugin { reviewed, .. } => *reviewed,
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Bundled => None,
            Self::WordPerchKey(key) | Self::OwnerKey(key) | Self::Plugin { key, .. } => Some(key),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedRecipe {
    pub key: String,
    pub hosts: Vec<String>,
    pub limits: Limits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub document: Document,
    pub origin: Origin,
}

impl Chosen {
    pub fn image(&self, recipe: &HarnessRecipe) -> Option<ImageRecipe> {
        let mut image = recipe.image_recipe().ok()?;
        image.signed = self.signed();
        Some(image)
    }

    pub fn signed(&self) -> Option<SignedRecipe> {
        self.origin.key().map(|key| SignedRecipe {
            key: key.to_owned(),
            hosts: self.document.hosts.clone(),
            limits: self.document.limits,
        })
    }
}

#[derive(Clone)]
pub struct Trust {
    allow_unreviewed: AllowFn,
    wordperch_keys: Keys,
    supplied: SuppliedFn,
}

impl std::fmt::Debug for Trust {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Trust")
    }
}

impl Default for Trust {
    fn default() -> Self {
        Self::allowing(Arc::new(|| false))
    }
}

impl Trust {
    pub fn allowing(allow_unreviewed: AllowFn) -> Self {
        Self {
            allow_unreviewed,
            wordperch_keys: signing::wordperch_keys(),
            supplied: Arc::new(Vec::new),
        }
    }

    #[must_use]
    pub fn supplying(mut self, supplied: SuppliedFn) -> Self {
        self.supplied = supplied;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn with_wordperch_keys_for_tests(mut self, keys: Keys) -> Self {
        self.wordperch_keys = keys;
        self
    }

    fn accepts(&self, origin: &Origin) -> bool {
        origin.reviewed() || (self.allow_unreviewed)()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub address: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    key: String,
    digest: String,
    recipe: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Kept {
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<Stored>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous: Option<Stored>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    #[serde(skip_serializing_if = "Option::is_none")]
    registry: Option<Source>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    approved: BTreeMap<String, Approval>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    programs: BTreeMap<String, Kept>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastFetch {
    pub at: Option<i64>,
    pub problem: Option<String>,
}

#[derive(Debug)]
pub struct Recipes {
    file: Option<PathBuf>,
    state: Mutex<State>,
    trust: Trust,
    pub(super) addresses: Addresses,
    pub(super) turn: tokio::sync::Mutex<()>,
    digests: crate::files::Digests,
    cache: Option<Arc<ProgramCache>>,
}

pub(super) struct Fetched {
    pub(super) recipe: Vec<u8>,
    pub(super) digest: String,
    pub(super) key: String,
}

impl Recipes {
    pub fn open(state: &Path, trust: Trust) -> Self {
        let file = state.join(FILE);
        let read = read(&file).unwrap_or_else(|problem| {
            tracing::warn!(%problem, "the recipe settings can't be read, so only the bundled recipes are used");
            State::default()
        });
        Self::with(Some(file), Some(Arc::new(ProgramCache::new(state))), read, trust)
    }

    pub fn only_bundled() -> Self {
        Self::with(None, None, State::default(), Trust::default())
    }

    fn with(file: Option<PathBuf>, cache: Option<Arc<ProgramCache>>, state: State, trust: Trust) -> Self {
        Self {
            file,
            state: Mutex::new(state),
            trust,
            addresses: Addresses::Official,
            turn: tokio::sync::Mutex::new(()),
            digests: crate::files::Digests::default(),
            cache,
        }
    }

    #[doc(hidden)]
    #[must_use]
    pub fn allowing_loopback_for_tests(mut self) -> Self {
        self.addresses = Addresses::LoopbackForTests;
        self.cache = self
            .cache
            .and_then(Arc::into_inner)
            .map(|cache| Arc::new(cache.allowing_loopback_for_tests()));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn downloading_at_most_for_tests(mut self, bytes: u64) -> Self {
        self.cache = self
            .cache
            .and_then(Arc::into_inner)
            .map(|cache| Arc::new(cache.at_most(bytes)));
        self
    }

    pub(super) const fn cache(&self) -> Option<&Arc<ProgramCache>> {
        self.cache.as_ref()
    }

    pub(super) fn recorded_approval(&self, program: &str) -> Option<Approval> {
        self.state().approved.get(program).cloned()
    }

    pub(super) fn record_approval(&self, program: &str, approval: Option<Approval>) -> Result<(), Refused> {
        self.change(|state| {
            match approval {
                Some(approval) => state.approved.insert(program.to_owned(), approval),
                None => state.approved.remove(program),
            };
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut State)) -> Result<(), Refused> {
        let mut state = self.state();
        let mut next = state.clone();
        change(&mut next);
        if next == *state {
            return Ok(());
        }
        let file = self
            .file
            .as_ref()
            .ok_or_else(|| Refused::new("This server can't keep recipe settings yet"))?;
        let text = serde_json::to_string(&next).map_err(|e| Refused::new(e.to_string()))?;
        crate::files::replace(file, text.as_bytes()).map_err(|e| Refused::new(e.message()))?;
        *state = next;
        Ok(())
    }

    pub fn registry(&self) -> Option<Source> {
        self.state().registry.clone()
    }

    pub fn use_registry(&self, address: &str, public_keys: &[String]) -> Result<(), Refused> {
        let address = address.trim().trim_end_matches('/');
        let named = Registry::address(address)
            .filter(|at| at.digest().is_none())
            .ok_or_else(|| Refused::new("Enter an OCI registry's address, like ghcr.io/example/recipes"))?;
        super::fetch::at(&named, "claude").ok_or_else(|| Refused::new("The registry's address is too long"))?;
        if public_keys.is_empty() || public_keys.len() > MAX_KEYS {
            return Err(Refused::new(
                "Add between one and five public keys that sign its recipes",
            ));
        }
        let mut keys = Vec::new();
        for text in public_keys {
            if signing::decode_key(text).is_none() {
                return Err(Refused::new(
                    "Paste the publisher's cosign public key, a P-256 key in PEM",
                ));
            }
            let text = text.trim().to_owned();
            if !keys.contains(&text) {
                keys.push(text);
            }
        }
        let source = Source {
            address: address.to_owned(),
            keys,
        };
        self.change(|state| {
            if state.registry.as_ref().is_some_and(|r| r.address != source.address) {
                state.programs.clear();
            }
            state.registry = Some(source);
        })
    }

    pub fn forget_registry(&self) -> Result<(), Refused> {
        self.change(|state| {
            state.registry = None;
            state.programs.clear();
        })
    }

    pub(super) fn keys(&self) -> Keys {
        trusted_keys(&self.trust, &self.state())
    }

    pub fn key_ids(&self) -> Vec<String> {
        self.keys().into_keys().collect()
    }

    fn origin(&self, key: &str) -> Origin {
        if self.trust.wordperch_keys.contains_key(key) {
            Origin::WordPerchKey(key.to_owned())
        } else {
            Origin::OwnerKey(key.to_owned())
        }
    }

    pub fn programs(&self) -> Vec<Program> {
        let supplied = self.supplied().into_iter().map(|one| one.program.clone());
        PROGRAMS.iter().cloned().chain(supplied).collect()
    }

    pub fn program(&self, id: &str) -> Option<Program> {
        self.programs().into_iter().find(|program| program.id == id)
    }

    fn supplied(&self) -> Vec<Arc<Supplied>> {
        (self.trust.supplied)()
    }

    pub fn brought_by_a_plugin(&self, id: &str) -> bool {
        self.supplied().iter().any(|one| one.program.id == id)
    }

    pub fn trusts(&self, signed: &SignedRecipe) -> bool {
        if plugin_key(&signed.key) {
            return self.supplied().iter().any(|one| one.key() == signed.key);
        }
        self.keys().contains_key(&signed.key) && self.trust.accepts(&self.origin(&signed.key))
    }

    pub(super) fn check_key(&self, key: &str) -> Result<(), Refused> {
        if self.trust.accepts(&self.origin(key)) {
            Ok(())
        } else {
            Err(Refused::new(NOT_REVIEWED))
        }
    }

    fn stored(&self, program: &str) -> Vec<Chosen> {
        let (kept, keys) = {
            let state = self.state();
            let kept = state.programs.get(program).cloned().unwrap_or_default();
            (kept, trusted_keys(&self.trust, &state))
        };
        [kept.current, kept.previous]
            .into_iter()
            .flatten()
            .filter(|stored| keys.contains_key(&stored.key))
            .filter_map(|stored| {
                Some(Chosen {
                    document: Document::parse(stored.recipe.as_bytes(), program, self.addresses).ok()?,
                    origin: self.origin(&stored.key),
                })
            })
            .collect()
    }

    pub fn known(&self, program: &str) -> Vec<Chosen> {
        let bundled = bundled(program).map(|document| Chosen {
            document: document.clone(),
            origin: Origin::Bundled,
        });
        let mut known: Vec<Chosen> =
            bundled
                .into_iter()
                .chain(self.stored(program).into_iter().filter(|chosen| {
                    self.trust.accepts(&chosen.origin) && chosen.document.suits(WORDPERCH_VERSION.trim())
                }))
                .collect();
        known.extend(
            self.supplied()
                .iter()
                .filter(|one| one.program.id == program)
                .map(|one| Chosen {
                    document: one.document.clone(),
                    origin: Origin::Plugin {
                        key: one.key(),
                        reviewed: one.reviewed,
                    },
                }),
        );
        known.sort_by(|a, b| b.document.order(&a.document));
        known
    }

    pub fn chosen(&self, program: &str, platform: &str) -> Option<Chosen> {
        let known = self.known(program);
        known
            .iter()
            .find(|chosen| chosen.document.downloads.contains_key(platform))
            .or_else(|| known.first())
            .cloned()
    }

    pub fn digest(&self, file: &Path) -> std::io::Result<String> {
        self.digests.of(file, "")
    }

    pub fn matching(&self, program: &str, platform: &str, file: &Path) -> Option<Chosen> {
        let mut known = self.known(program);
        known.retain(|chosen| chosen.document.downloads.contains_key(platform));
        if known.len() > 1 || self.approval(program).is_some() {
            self.digest(file).ok()?;
            known.retain(|chosen| {
                let download = chosen.document.downloads.get(platform);
                download.is_some_and(|d| self.digests.matches(file, &d.sha256))
            });
        }
        known.into_iter().next()
    }

    pub fn last_fetch(&self, program: &str) -> LastFetch {
        let state = self.state();
        let kept = state.programs.get(program);
        LastFetch {
            at: kept.and_then(|k| k.checked_at),
            problem: kept.and_then(|k| k.problem.clone()),
        }
    }

    pub(super) fn note(&self, program: &str, now: SystemTime, problem: Option<String>) {
        let kept = self.change(|state| {
            let kept = state.programs.entry(program.to_owned()).or_default();
            kept.checked_at = Some(crate::status::epoch(now));
            kept.problem = problem;
        });
        if let Err(refused) = kept {
            tracing::warn!(problem = %refused, "the recipe check could not be recorded");
        }
    }

    pub(super) fn accept(&self, id: &str, fetched: Fetched) -> Result<bool, Refused> {
        self.check_key(&fetched.key)?;
        let offered = Document::parse(&fetched.recipe, id, self.addresses)?;
        let known = self.program(id);
        let name = known.as_ref().map_or(id, |p| p.name.as_ref());
        if !offered.suits(WORDPERCH_VERSION.trim()) {
            return Err(Refused::new(format!(
                "The recipe for {name} {} needs WordPerch {} or newer. This server runs {}",
                offered.version,
                offered.minimum_wordperch,
                WORDPERCH_VERSION.trim()
            )));
        }
        let stored = self.stored(id);
        let floor = stored
            .iter()
            .map(|chosen| &chosen.document)
            .chain(bundled(id))
            .max_by(|a, b| a.order(b));
        match floor.map(|floor| (offered.order(floor), *floor == offered, floor)) {
            Some((Ordering::Less, _, floor)) => {
                return Err(Refused::new(format!(
                    "The registry offers {name} {}, revision {}, older than {}, revision {}, which this server \
                     already has. The newer recipe was kept",
                    offered.version, offered.revision, floor.version, floor.revision
                )));
            }
            Some((Ordering::Equal, false, _)) => {
                return Err(Refused::new(format!(
                    "The registry changed its recipe for {name} {} without a new revision. The first one was kept",
                    offered.version
                )));
            }
            Some((Ordering::Equal, true, _)) => return Ok(false),
            _ => {}
        }
        let recipe = String::from_utf8(fetched.recipe).map_err(|_| Refused::new("The recipe isn't readable"))?;
        self.change(|state| {
            let kept = state.programs.entry(id.to_owned()).or_default();
            kept.previous = kept.current.take();
            kept.current = Some(Stored {
                key: fetched.key,
                digest: fetched.digest,
                recipe,
            });
        })?;
        Ok(true)
    }

    pub fn declarations(&self, running: &dyn Fn(&str) -> Option<SignedRecipe>) -> Vec<Declaration> {
        self.programs()
            .iter()
            .map(|program| {
                let mut declaration = super::declaration(program);
                if declaration.recipe.is_none() {
                    let chosen = self.known(&program.id).into_iter().next();
                    declaration.recipe = chosen.and_then(|chosen| chosen.document.recipe());
                }
                if let (Some(recipe), Some(signed)) = (
                    declaration.recipe.as_mut(),
                    running(&program.id).filter(|signed| self.trusts(signed)),
                ) {
                    recipe.egress = signed.hosts;
                }
                declaration
            })
            .collect()
    }
}

fn trusted_keys(trust: &Trust, state: &State) -> Keys {
    let mut keys = trust.wordperch_keys.clone();
    if let Some(registry) = &state.registry {
        for text in &registry.keys {
            if let Some(raw) = signing::decode_key(text) {
                keys.insert(signing::key_id(&raw), raw.to_vec());
            }
        }
    }
    keys
}

fn read(file: &Path) -> Result<State, String> {
    match std::fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(State::default()),
        Err(e) => return Err(e.to_string()),
        Ok(meta) if !meta.is_file() => return Err("it must be a regular file".to_owned()),
        Ok(_) => {}
    }
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

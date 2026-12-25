use std::cmp::Ordering;

use super::book::{Chosen, Recipes};
use super::document::{AMD64, ARM64, Document};
use super::{HarnessRecipe, ImageRecipe};
use crate::Refused;
use crate::cache::Placed;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Discovery {
    #[default]
    Pinned,
    Revisions,
    Patches,
    Newer,
}

impl Discovery {
    pub fn permits(self, installed: &Document, candidate: &Document, platform: &str) -> bool {
        if installed.program != candidate.program || !candidate.downloads.contains_key(platform) {
            return false;
        }
        if candidate == installed {
            return true;
        }
        if candidate.order(installed) != Ordering::Greater {
            return false;
        }
        match self {
            Self::Pinned => false,
            Self::Revisions => candidate.version == installed.version,
            Self::Patches => {
                let series = |d: &Document| d.version.split('.').take(2).collect::<Vec<_>>().join(".");
                series(candidate) == series(installed)
            }
            Self::Newer => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub selected: Chosen,
    pub image: ImageRecipe,
    pub fingerprint: String,
}

#[derive(Debug)]
pub struct Identity<'a> {
    pub platform: &'a str,
    pub plugin: &'a str,
    pub helpers: &'a str,
    pub builder: &'a str,
}

impl Chosen {
    pub fn candidate(&self, inputs: &Identity<'_>) -> Result<Candidate, Refused> {
        if !matches!(inputs.platform, AMD64 | ARM64)
            || ![inputs.plugin, inputs.helpers, inputs.builder]
                .into_iter()
                .all(|digest| digest.len() == 64 && digest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        {
            return Err(Refused::new("Identify the native platform and all build inputs"));
        }
        let recipe = self
            .document
            .harness(inputs.platform)
            .ok_or_else(|| Refused::new(self.document.missing(inputs.platform)))?;
        let image = self
            .image(&recipe)
            .ok_or_else(|| Refused::new("Missing program checksum"))?;
        let fields = (
            "wordperch-local-build-v1",
            inputs.platform,
            inputs.plugin,
            inputs.helpers,
            inputs.builder,
            self.origin.key(),
            &self.document,
        );
        let bytes =
            serde_json::to_vec(&fields).map_err(|_| Refused::new("Cannot serialize the pinned build inputs"))?;
        Ok(Candidate {
            selected: self.clone(),
            image,
            fingerprint: crate::sha256(&bytes),
        })
    }

    pub(super) fn matches_plan(&self, recipe: &HarnessRecipe, platform: &str, input: &Placed) -> bool {
        let Some(mut expected) = self.document.harness(platform) else {
            return false;
        };
        match input {
            Placed::Download(pin) => {
                if pin.source != expected.source || expected.sha256.as_ref() != Some(&pin.sha256) {
                    return false;
                }
            }
            Placed::File(_) if recipe.source == "local" && self.document.program == "claude" => {
                expected.source.clone_from(&recipe.source);
                expected.version.clone_from(&recipe.version);
                expected.sha256.clone_from(&recipe.sha256);
            }
            Placed::File(_) => {}
        }
        &expected == recipe
    }
}

impl Recipes {
    pub fn discover(&self, installed: &Document, inputs: &Identity<'_>, policy: Discovery) -> Option<Candidate> {
        self.known(&installed.program)
            .into_iter()
            .filter(|item| item.document != *installed && policy.permits(installed, &item.document, inputs.platform))
            .find_map(|chosen| chosen.candidate(inputs).ok())
    }
}

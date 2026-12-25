use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::book::{Chosen, Recipes};
use super::document::PLATFORMS;
use super::{HarnessRecipe, ImageRecipe};
use crate::Refused;
use crate::cache::{Pin, Placed, Supply};
use crate::images::ProgramSource;
use crate::libraries::{Companions, Libraries};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub terms: String,
    pub at: i64,
}

#[derive(Debug, Clone)]
pub struct Build {
    pub recipe: ImageRecipe,
    pub source: ProgramSource,
    pub libraries: Option<Libraries>,
    pub companions: Option<Companions>,
}

fn pin(source: &str, sha256: &str) -> Pin {
    Pin {
        source: source.to_owned(),
        sha256: sha256.to_owned(),
    }
}

impl Recipes {
    pub fn approval(&self, id: &str) -> Option<Approval> {
        let terms = self.program(id)?.terms;
        self.recorded_approval(id).filter(|approval| approval.terms == terms)
    }

    pub fn approve(&self, id: &str, terms: &str, now: SystemTime) -> Result<(), Refused> {
        let known = self
            .program(id)
            .ok_or_else(|| Refused::new(format!("There is no program called {id}")))?;
        if terms != known.terms {
            return Err(Refused::new(format!(
                "{}'s terms are at {}. Read them there before you approve the download",
                known.vendor, known.terms
            )));
        }
        if self.approval(id).is_some() {
            return Ok(());
        }
        self.record_approval(
            id,
            Some(Approval {
                terms: terms.to_owned(),
                at: crate::status::epoch(now),
            }),
        )
    }

    pub fn withdraw(&self, id: &str) -> Result<(), Refused> {
        self.record_approval(id, None)
    }

    pub fn choose(&self, id: &str, platform: &str, file: Option<&Path>) -> Option<(Chosen, Option<Placed>)> {
        let newest = self.chosen(id, platform)?;
        let own = file.and_then(|file| Some((self.matching(id, platform, file)?, file)));
        let download = newest
            .document
            .downloads
            .get(platform)
            .filter(|_| self.approval(id).is_some());
        match (own, download, file) {
            (Some((own, file)), Some(_), _) if own == newest => Some((own, Some(Placed::File(file.to_owned())))),
            (_, Some(download), _) => {
                let program = Placed::Download(pin(&download.source, &download.sha256));
                Some((newest, Some(program)))
            }
            (Some((own, file)), None, _) => Some((own, Some(Placed::File(file.to_owned())))),
            (None, None, file) => Some((newest, file.map(|file| Placed::File(file.to_owned())))),
        }
    }

    pub fn build(
        &self,
        chosen: &Chosen,
        mut recipe: HarnessRecipe,
        platform: &str,
        program: Placed,
        libraries: Option<PathBuf>,
    ) -> Option<Build> {
        if !chosen.matches_plan(&recipe, platform, &program)
            || (matches!(program, Placed::Download(_)) && self.approval(&chosen.document.program).is_none())
        {
            return None;
        }
        let supplied = self.cache().is_some() && self.approval(&chosen.document.program).is_some();
        let download = chosen.document.downloads.get(platform).filter(|_| supplied);
        let companions = download.map_or_default(|download| download.companions.clone());
        let packages = download
            .filter(|_| libraries.is_none())
            .map_or_default(|download| download.libraries.clone());
        let pins = packages.iter().map(|l| pin(&l.source, &l.sha256));
        let pins = pins
            .chain(companions.iter().map(|c| pin(&c.source, &c.sha256)))
            .collect();
        recipe.libraries.clone_from(&packages);
        recipe.companions.clone_from(&companions);
        let source = match (program, self.cache()) {
            (Placed::File(file), _) if packages.is_empty() && companions.is_empty() => ProgramSource::Local(file),
            (program, Some(cache)) => ProgramSource::Supplied(Supply {
                cache: Arc::clone(cache),
                program,
                extras: pins,
            }),
            (_, None) => return None,
        };
        let libraries = libraries.map(Libraries::Folder).or_else(|| {
            let cache = Arc::clone(self.cache()?);
            (!packages.is_empty()).then_some(Libraries::Packages { cache, packages })
        });
        let companions = self.cache().filter(|_| !companions.is_empty()).map(|cache| Companions {
            cache: Arc::clone(cache),
            programs: companions,
        });
        Some(Build {
            recipe: chosen.image(&recipe)?,
            source,
            libraries,
            companions,
        })
    }

    pub async fn tidy(&self) {
        let Some(cache) = self.cache() else { return };
        let programs = self.programs();
        let approved = programs.iter().filter(|program| self.approval(&program.id).is_some());
        let wanted: BTreeSet<String> = approved
            .flat_map(|program| PLATFORMS.map(|platform| self.checksums(&program.id, platform)))
            .flatten()
            .collect();
        cache.keep_only(&wanted).await;
    }

    fn checksums(&self, id: &str, platform: &str) -> Vec<String> {
        self.chosen(id, platform)
            .and_then(|chosen| chosen.document.downloads.get(platform).cloned())
            .map_or_default(|download| {
                let libraries = download.libraries.into_iter().map(|library| library.sha256);
                let companions = download.companions.into_iter().map(|companion| companion.sha256);
                libraries.chain(companions).chain([download.sha256]).collect()
            })
    }
}

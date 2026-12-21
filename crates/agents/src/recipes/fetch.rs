use std::time::SystemTime;

use wordperch_artifacts::registry::{Problem, Reference, Registry};

use super::book::{Fetched, Recipes};
use super::document::{Addresses, MAX_BYTES, MEDIA_TYPE};
use crate::Refused;

const LARGEST: u64 = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refreshed {
    Off,
    Unchanged,
    Updated,
    Kept(String),
}

pub(super) fn at(registry: &Reference, program: &str) -> Option<Reference> {
    let tag = registry.tag().unwrap_or("latest");
    Registry::address(&format!(
        "{}/{}/{program}:{tag}",
        registry.registry(),
        registry.repository()
    ))
}

impl Recipes {
    pub async fn refresh(&self, program: &str, now: SystemTime) -> Refreshed {
        let _turn = self.turn.lock().await;
        let Some(source) = self.registry() else {
            return Refreshed::Off;
        };
        let accepted = match self.fetch(&source.address, program).await {
            Ok(fetched) => self.accept(program, fetched),
            Err(refused) => Err(refused),
        };
        match accepted {
            Ok(updated) => {
                self.note(program, now, None);
                if updated {
                    Refreshed::Updated
                } else {
                    Refreshed::Unchanged
                }
            }
            Err(refused) => {
                tracing::info!(program, problem = %refused, "the registry's recipe was not taken");
                self.note(program, now, Some(refused.0.clone()));
                Refreshed::Kept(refused.0)
            }
        }
    }

    async fn fetch(&self, address: &str, program: &str) -> Result<Fetched, Refused> {
        let mut registry = Registry::new(LARGEST).map_err(refused)?;
        if self.addresses == Addresses::LoopbackForTests {
            registry = registry.allowing_loopback_http_for_tests();
        }
        let at = Registry::address(address)
            .and_then(|registry| at(&registry, program))
            .ok_or_else(|| Refused::new("The registry's address isn't valid"))?;
        let artifact = registry.open(&at).await.map_err(refused)?;
        let key = artifact
            .signer(&self.keys())
            .await
            .map_err(refused)?
            .ok_or_else(|| Refused::new("The recipe isn't signed by a key you trust for this registry"))?;
        self.check_key(&key)?;
        let layer = artifact
            .only_layer()
            .filter(|layer| layer.media_type == MEDIA_TYPE)
            .ok_or_else(|| Refused::new("The registry holds something other than a recipe this WordPerch reads"))?;
        let limit = u64::try_from(MAX_BYTES).unwrap_or(u64::MAX);
        if u64::try_from(layer.size).map_or(true, |size| size > limit) {
            return Err(Refused::new("The recipe is larger than 64 KB"));
        }
        Ok(Fetched {
            recipe: artifact.blob(layer, limit).await.map_err(refused)?,
            digest: artifact.digest().to_owned(),
            key,
        })
    }
}

fn refused(problem: Problem) -> Refused {
    if problem == Problem::Answered(404) {
        return Refused::new("The registry has no recipe for this program");
    }
    Refused::new(problem.message().trim_end_matches('.'))
}

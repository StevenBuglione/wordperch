use super::{ImageFacts, LedgerEntry, RecipeImages};
use crate::Error;
use crate::recipes::ImageRecipe;
use crate::recipes::supplied::plugin_key;
use crate::updates::Helper;

fn brought(facts: &ImageFacts) -> bool {
    facts.signed.as_ref().is_some_and(|signed| plugin_key(&signed.key))
}

impl RecipeImages {
    pub async fn lost(&self, program: &str) -> bool {
        let Some(entry) = self.ledger.get(program) else {
            return false;
        };
        matches!(self.runtime.image(&entry.current).await, Err(Error::Refused(_)))
    }

    pub async fn has_another_helper(&self, recipe: &ImageRecipe, helper: &Helper) -> bool {
        let entry = self.ledger.get(&recipe.program);
        let same = |facts: &ImageFacts| {
            facts.version == recipe.version && facts.sha256 == recipe.sha256 && facts.signed == recipe.signed
        };
        if !entry.as_ref().and_then(LedgerEntry::running).is_some_and(same) {
            return false;
        }
        let Some(image) = self.current(&recipe.program).await else {
            return false;
        };
        let labels = self.runtime.labels(&image).await;
        labels.is_ok_and(|labels| labels.get(helper.label) != Some(&helper.sha256))
    }

    fn distrusts(&self, facts: &ImageFacts) -> bool {
        facts.signed.as_ref().is_some_and(|signed| !(self.trusts)(signed))
    }

    pub fn untrusted(&self, program: &str) -> bool {
        let entry = self.ledger.get(program);
        entry.is_some_and(|entry| entry.running().is_some_and(|facts| self.distrusts(facts)))
    }

    pub fn outlived_its_plugin(&self, program: &str) -> bool {
        let left = |facts: &ImageFacts| brought(facts) && self.distrusts(facts);
        let entry = self.ledger.get(program);
        entry.is_some_and(|entry| entry.running().is_some_and(left))
    }

    pub(super) fn left_by_its_plugin(&self, entry: Option<&LedgerEntry>, candidate: &str) -> Option<String> {
        let facts = entry?.running()?;
        let left = facts.image != candidate && brought(facts) && self.distrusts(facts);
        left.then(|| facts.image.clone())
    }

    pub async fn reinstate(&self, program: &str, revision: &str) -> Result<bool, Error> {
        let Some(entry) = self.ledger.get(program) else {
            return Ok(false);
        };
        let Some(facts) = entry.previous.as_ref().and_then(|image| entry.facts.get(image)) else {
            return Ok(false);
        };
        let image = facts.image.clone();
        if facts.revision != revision || self.verify(&image, program, Some(facts)).await.is_some() {
            return Ok(false);
        }
        let next = LedgerEntry {
            current: image,
            previous: Some(entry.current),
            facts: entry.facts,
            held: None,
        };
        self.ledger.put(program, next)?;
        Ok(true)
    }
}

use wordperch_contract::types as t;

use super::book::{Origin, Recipes};
use super::programs::Program;

impl Recipes {
    pub fn view(&self, platform: &str) -> t::AgentRecipes {
        t::AgentRecipes {
            registry: self.registry().map(|source| t::AgentRecipeRegistry {
                address: source.address,
                key_ids: self.key_ids(),
            }),
            programs: self
                .programs()
                .iter()
                .filter_map(|program| self.program_view(program, platform))
                .collect(),
        }
    }

    fn program_view(&self, program: &Program, platform: &str) -> Option<t::AgentRecipe> {
        let chosen = self.chosen(&program.id, platform)?;
        let download = chosen.document.downloads.get(platform);
        let approval = self.approval(&program.id);
        let last = self.last_fetch(&program.id);
        Some(t::AgentRecipe {
            id: program.id.to_string(),
            name: program.name.to_string(),
            version: chosen.document.version.clone(),
            revision: chosen.document.revision,
            origin: match chosen.origin {
                Origin::Bundled => t::AgentRecipeOrigin::Bundled,
                Origin::WordPerchKey(_) => t::AgentRecipeOrigin::WordPerch,
                Origin::OwnerKey(_) => t::AgentRecipeOrigin::Owner,
                Origin::Plugin { .. } => t::AgentRecipeOrigin::Plugin,
            },
            reviewed: chosen.origin.reviewed(),
            notice: (!chosen.origin.reviewed()).then(|| {
                format!(
                    "WordPerch hasn't reviewed this program. You're responsible for following {}'s terms.",
                    program.vendor
                )
            }),
            signed_by: match &chosen.origin {
                Origin::WordPerchKey(key) | Origin::OwnerKey(key) => Some(key.clone()),
                Origin::Bundled | Origin::Plugin { .. } => None,
            },
            vendor: program.vendor.to_string(),
            terms: program.terms.to_string(),
            approved: approval.is_some(),
            approved_at: approval.map(|approval| approval.at),
            sources: download.map_or_default(|download| {
                let libraries = download.libraries.iter().map(|library| library.source.clone());
                let companions = download.companions.iter().map(|companion| companion.source.clone());
                let extras = companions.chain(libraries);
                std::iter::once(download.source.clone()).chain(extras).collect()
            }),
            unavailable: download.is_none().then(|| chosen.document.missing(platform)),
            checked_at: last.at,
            problem: last.problem,
        })
    }
}

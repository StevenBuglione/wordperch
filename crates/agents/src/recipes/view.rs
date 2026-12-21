use wordperch_contract::types as t;

use super::book::{Origin, Recipes};
use super::programs::{PROGRAMS, Program};

impl Recipes {
    pub fn view(&self, platform: &str) -> t::AgentRecipes {
        t::AgentRecipes {
            registry: self.registry().map(|source| t::AgentRecipeRegistry {
                address: source.address,
                key_ids: self.key_ids(),
            }),
            programs: PROGRAMS
                .iter()
                .filter_map(|program| self.program_view(program, platform))
                .collect(),
        }
    }

    fn program_view(&self, program: &Program, platform: &str) -> Option<t::AgentRecipe> {
        let chosen = self.chosen(program.id, platform)?;
        let download = chosen.document.downloads.get(platform);
        let approval = self.approval(program.id);
        let last = self.last_fetch(program.id);
        Some(t::AgentRecipe {
            id: program.id.to_owned(),
            name: program.name.to_owned(),
            version: chosen.document.version.clone(),
            revision: chosen.document.revision,
            origin: match chosen.origin {
                Origin::Bundled => t::AgentRecipeOrigin::Bundled,
                Origin::WordPerchKey(_) => t::AgentRecipeOrigin::WordPerch,
                Origin::OwnerKey(_) => t::AgentRecipeOrigin::Owner,
            },
            reviewed: chosen.origin.reviewed(),
            signed_by: chosen.origin.key().map(str::to_owned),
            vendor: program.vendor.to_owned(),
            terms: program.terms.to_owned(),
            approved: approval.is_some(),
            approved_at: approval.map(|approval| approval.at),
            sources: download.map_or_default(|download| {
                let libraries = download.libraries.iter().map(|library| library.source.clone());
                std::iter::once(download.source.clone()).chain(libraries).collect()
            }),
            unavailable: download.is_none().then(|| chosen.document.missing(platform)),
            checked_at: last.at,
            problem: last.problem,
        })
    }
}

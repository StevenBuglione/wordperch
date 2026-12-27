use wordperch_agents::words::said;
use wordperch_contract::types as t;
use wordperch_core::language::Language;

fn again(kept: &mut Option<String>, language: Language) {
    if let Some(text) = kept {
        *text = said(text, language);
    }
}

pub(super) fn recipes(mut kept: t::AgentRecipes, language: Language) -> t::AgentRecipes {
    for recipe in &mut kept.programs {
        again(&mut recipe.unavailable, language);
        again(&mut recipe.problem, language);
    }
    kept
}

pub(super) fn status(mut kept: t::AgentRuntimeStatus, language: Language) -> t::AgentRuntimeStatus {
    again(&mut kept.unavailable, language);
    again(&mut kept.warning, language);
    for check in kept.harnesses.iter_mut().filter_map(|one| one.last_check.as_mut()) {
        for reason in check.reasons.iter_mut().flatten() {
            *reason = said(reason, language);
        }
    }
    for proxy in kept.egress.iter_mut().flatten() {
        again(&mut proxy.problem, language);
    }
    kept.recipes = kept.recipes.map(|all| recipes(all, language));
    kept
}

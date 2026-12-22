use std::time::SystemTime;

use wordperch_contract::types as t;

use super::AgentHost;
use crate::Refused;
use crate::recipes::document::{AMD64, ARM64};

const fn here() -> &'static str {
    if cfg!(target_arch = "aarch64") { ARM64 } else { AMD64 }
}

impl AgentHost {
    fn platform(&self) -> String {
        self.runtime
            .as_ref()
            .and_then(|runtime| runtime.platform().ok())
            .unwrap_or_else(|| here().to_owned())
    }

    pub fn recipes_view(&self) -> t::AgentRecipes {
        self.recipes.view(&self.platform())
    }

    pub async fn use_recipe_registry(&self, address: &str, keys: &[String]) -> Result<t::AgentRecipes, Refused> {
        self.recipes.use_registry(address, keys)?;
        Ok(self.recipes_changed().await)
    }

    pub async fn forget_recipe_registry(&self) -> Result<t::AgentRecipes, Refused> {
        self.recipes.forget_registry()?;
        Ok(self.recipes_changed().await)
    }

    pub async fn approve_download(
        &self,
        program: &str,
        approval: &t::AgentDownloadApproval,
    ) -> Result<t::AgentRecipes, Refused> {
        if approval.approved {
            self.recipes.approve(program, &approval.terms, SystemTime::now())?;
            self.images.request(program);
        } else {
            self.recipes.withdraw(program)?;
            self.images.withdraw(program);
        }
        self.recipes.tidy().await;
        Ok(self.recipes_view())
    }

    async fn recipes_changed(&self) -> t::AgentRecipes {
        self.recipes.tidy().await;
        for program in self.recipes.programs() {
            self.images.request(&program.id);
        }
        self.recipes_view()
    }
}

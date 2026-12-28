use wordperch_core::language::Language;
use wordperch_plugins_api::folders::Overview;
use wordperch_store::{Error, Result};

use super::Host;
use crate::folders;
use crate::manifest::FoldersSpec;
use crate::shelf::said;

const NOT_FOUND: Error = Error::Failure("plugin_folder_not_found");

impl Host {
    fn folders_spec(&self, id: &str) -> Option<FoldersSpec> {
        self.valid(id).and_then(|(_, package)| package.manifest.folders)
    }

    fn change_folders<T>(
        &self,
        id: &str,
        change: impl FnOnce(&rusqlite::Transaction<'_>, i64) -> Result<T>,
    ) -> Result<T> {
        self.folders_spec(id).ok_or(NOT_FOUND)?;
        let now = (self.0.services.clock)();
        let changed = self.0.services.store.write(|tx| change(tx, now))?;
        if let Some(running) = self.plugin(id) {
            running.nudge();
        }
        Ok(changed)
    }

    pub fn folders(&self, id: &str, language: Language) -> Result<Option<Overview>> {
        let Some(spec) = self.folders_spec(id) else {
            return Ok(None);
        };
        let services = &self.0.services;
        services
            .store
            .read(|db| folders::overview(db, id, &spec, &services.folders))
            .map(|found| Overview {
                label: said(found.label, language),
                help: said(found.help, language),
                ..found
            })
            .map(Some)
    }

    pub fn choose_folder(&self, id: &str, directory: &str) -> Result<()> {
        let shared = &self.0.services.folders;
        self.change_folders(id, |tx, now| folders::choose(tx, id, shared, directory, now))
    }

    pub fn remove_folder(&self, id: &str, folder: &str) -> Result<()> {
        let removed = self.change_folders(id, |tx, _| folders::remove(tx, id, folder))?;
        removed.then_some(()).ok_or(NOT_FOUND)
    }

    pub fn look_again(&self, id: &str) -> Result<()> {
        self.change_folders(id, |tx, now| folders::look_again(tx, id, now))
    }
}

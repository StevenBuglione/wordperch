use std::collections::BTreeSet;
use std::path::Path;

use wordperch_contract::types::{MarketplaceCategory, MarketplaceItem, MarketplaceState};
use wordperch_core::language::Language;
use wordperch_plugins_api::host::S3_STORAGE;
use wordperch_plugins_api::market::Offer;
use wordperch_store::{Store, StoreError};

use super::{Market, items::ICON};
use crate::host::registry::failure;
use crate::registry::Error;
use crate::shelf::{Entry, Shelf, known};
use crate::{state, versions};

fn get_again(language: Language) -> String {
    let said = language.pick(
        "It isn't on this server now. Its settings are still here.",
        "Ahora no está en este servidor. Sus ajustes siguen aquí.",
    );
    said.to_owned()
}

fn from_its_file(language: Language) -> String {
    let said = language.pick(
        "This copy of WordPerch doesn't include it. Add its file under Custom plugins. Its settings are still here.",
        "Esta copia de WordPerch no lo incluye. Añade su archivo en Complementos personalizados. Sus ajustes siguen \
         aquí.",
    );
    said.to_owned()
}

fn not_included(language: Language) -> String {
    let said = language.pick(
        "This copy of WordPerch doesn't include it. Install a complete copy of WordPerch, or add its file under \
         Custom plugins.",
        "Esta copia de WordPerch no lo incluye. Instala una copia completa de WordPerch o añade su archivo en \
         Complementos personalizados.",
    );
    said.to_owned()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AfterRestore {
    pub come_back: Vec<String>,
    pub missing: Vec<String>,
}

pub fn after_restore(store: &Store, shelf: &Shelf, in_use: &[&str]) -> Result<AfterRestore, StoreError> {
    versions::note_restore(store)?;
    let mut used: BTreeSet<String> = state::turned_on(store)?.into_iter().collect();
    used.extend(versions::waiting(store)?);
    for id in in_use {
        if !versions::settled(store, id)? {
            used.insert((*id).to_owned());
        }
    }
    let mut found = AfterRestore::default();
    for id in used {
        let name = called(store, shelf, &id)?;
        if shelf.holds(&id) {
            found.come_back.push(name);
        } else {
            found.missing.push(name);
        }
    }
    Ok(found)
}

pub fn storage_was_here(store: &Store, folder: &Path) -> Result<bool, StoreError> {
    let on = state::turned_on(store)?.iter().any(|id| id == S3_STORAGE);
    Ok(on || folder.join(format!("{S3_STORAGE}.wasm")).is_file())
}

fn called(store: &Store, shelf: &Shelf, id: &str) -> Result<String, StoreError> {
    if let Some(entry) = shelf.entry(id).or_else(|| known(id)) {
        return Ok(entry.name);
    }
    Ok(versions::name(store, id)?.unwrap_or_else(|| id.to_owned()))
}

fn unlisted(id: &str, name: String, entry: Option<Entry>, language: Language) -> MarketplaceItem {
    let told = entry.map(|entry| entry.in_language(language));
    let (icon, category, summary) = told.map_or_else(
        || (ICON.to_owned(), MarketplaceCategory::Other, String::new()),
        |entry| (entry.icon, entry.category, entry.summary),
    );
    MarketplaceItem {
        release: None,
        id: id.to_owned(),
        name,
        icon,
        category,
        summary,
        maker: String::new(),
        version: String::new(),
        installed: None,
        size: 0,
        gets: Vec::new(),
        know: Vec::new(),
        sees: Vec::new(),
        stops: None,
        keeps: Some(true),
        missing: Some(true),
        data: None,
        permissions: Vec::new(),
        reviewed: true,
        registry: None,
        program: None,
        state: MarketplaceState::Unavailable,
        problem: Some(from_its_file(language)),
        asks: Vec::new(),
        progress: None,
    }
}

fn offered_again(item: &mut MarketplaceItem, language: Language) {
    item.missing = Some(true);
    item.keeps = Some(true);
    if item.state == MarketplaceState::Get {
        item.problem = Some(get_again(language));
    }
}

impl Market {
    pub(super) fn absent(&self, id: &str, language: Language) -> (MarketplaceState, Option<String>) {
        let why = (!self.shelf.holds(id)).then(|| not_included(language));
        (MarketplaceState::Get, why)
    }

    fn missing(&self) -> Result<Vec<String>, Error> {
        let mut missing = Vec::new();
        for id in versions::waiting(&self.store)? {
            if self.host.info(&id).map_err(failure)?.is_none() {
                missing.push(id);
            }
        }
        Ok(missing)
    }

    pub(super) fn add_missing(&self, offers: &mut Vec<Offer>, language: Language) -> Result<(), Error> {
        for id in self.missing()? {
            match offers.iter_mut().find(|offer| offer.item.id == id) {
                Some(offer) => offered_again(&mut offer.item, language),
                None => offers.push(Offer {
                    item: unlisted(&id, called(&self.store, &self.shelf, &id)?, known(&id), language),
                    program: None,
                }),
            }
        }
        Ok(())
    }

    pub fn forget_missing(&self, id: &str, keep: bool) -> Result<(), Error> {
        if keep {
            state::turn_off(&self.store, id)?;
        } else {
            state::delete(&self.store, id)?;
        }
        Ok(versions::no_longer_waits(&self.store, id)?)
    }
}

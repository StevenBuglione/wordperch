use std::path::Path;

use wordperch_plugins::market::missing::{self, AfterRestore};
use wordperch_plugins::shelf::{self, Shelf};
use wordperch_server::Wired;
use wordperch_store::{DATABASE_FILE, Store, StoreError};

pub(crate) fn shelf() -> Shelf {
    shelf::source(&|name: &str| std::env::var(name).ok()).into()
}

pub(crate) fn note(state: &Path) -> Result<AfterRestore, StoreError> {
    let store = Store::open(state.join(DATABASE_FILE))?;
    let in_use = store.read(|db| Ok::<_, StoreError>(wordperch_http::api::parts_in_a_backup::<Wired>(db)))?;
    missing::after_restore(&store, &shelf(), &in_use)
}

pub(crate) fn words(found: &AfterRestore) -> Vec<String> {
    let mut words = Vec::new();
    if !found.come_back.is_empty() {
        let names = found.come_back.join(", ");
        words.push(format!("These plugins come back when WordPerch starts: {names}."));
    }
    if !found.missing.is_empty() {
        let names = found.missing.join(", ");
        words.push(format!(
            "This server doesn't have every plugin the backup used. Install these under Plugins to use them again: {names}. \
             Your data and their settings were restored."
        ));
    }
    words
}

pub(crate) fn note_in_the_log(state: &Path) {
    match note(state) {
        Ok(found) => {
            let told = words(&found).join(" ");
            if found.missing.is_empty() {
                tracing::info!("{told}");
            } else {
                tracing::warn!("{told}");
            }
        }
        Err(error) => tracing::warn!(%error, "plugins the backup used may need installing again under Plugins"),
    }
}

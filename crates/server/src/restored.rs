use std::path::Path;

use wordperch_plugins::market::missing::{self, AfterRestore};
use wordperch_plugins::shelf::{self, Shelf};
use wordperch_server::Wired;
use wordperch_store::{DATABASE_FILE, Store, StoreError};

const COPIES_STOPPED: &str = "Backups aren't being copied to storage: no backup holds the storage's address and keys. If you \
                              used it, set copying up again under Backups.";

pub(crate) fn shelf() -> Shelf {
    shelf::source(&|name: &str| std::env::var(name).ok()).into()
}

pub(crate) struct Restored {
    plugins: AfterRestore,
    copies_stopped: bool,
}

pub(crate) fn note(state: &Path) -> Result<Restored, StoreError> {
    let store = Store::open(state.join(DATABASE_FILE))?;
    let in_use = store.read(|db| Ok::<_, StoreError>(wordperch_http::api::parts_in_a_backup::<Wired>(db)))?;
    let copies = store.write(|db| wordperch_http::api::copies_stop_with_a_restore::<Wired>(db));
    Ok(Restored {
        plugins: missing::after_restore(&store, &shelf(), &in_use)?,
        copies_stopped: copies.unwrap_or(true),
    })
}

pub(crate) fn words(restored: &Restored) -> Vec<String> {
    let found = &restored.plugins;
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
    if restored.copies_stopped {
        words.push(COPIES_STOPPED.to_owned());
    }
    words
}

fn log(restored: &Restored) {
    let AfterRestore { come_back, missing } = &restored.plugins;
    tracing::info!(plugins = ?come_back, "plugins the backup used and this server has");
    if !missing.is_empty() {
        tracing::warn!(plugins = ?missing, "this server doesn't have these plugins; install them under Plugins");
    }
    if restored.copies_stopped {
        tracing::warn!("backups aren't being copied to storage; set copying up again under Backups");
    }
}

pub(crate) fn note_in_the_log(state: &Path) {
    match note(state) {
        Ok(restored) => log(&restored),
        Err(error) => tracing::warn!(%error, "plugins the backup used may need installing again under Plugins"),
    }
}

//! What Kotlin's `Library` wrote when it was built at start (M10 slice S8d), before anything listens: the Kavita keys
//! servers before #91 sealed in `library_reader` move into each reader's vault (`moveKeysIntoVault`), then the first
//! library's catalogue entries stored before #187 get their ISBN-13 (`Catalog.fillIsbn13`).
//!
//! Kotlin builds the `Library` only once `LibrarySetup.load` finds everything a served library needs (the rule in
//! [`super::served`]): a first library, or `WORDPERCH_KAVITA_URL`; an address that parses; the installation key; and
//! the CA bundle, when one is set. Without them it writes neither. Production builds no library beside the first
//! (`SharedLibraries.NONE`), so only the first library's catalogue is filled. A library Kotlin opened later (the
//! owner's setup, a replacement, a reload) is new or was already filled here, so the start is the one time that
//! matters.

use wordperch_library::{catalog, source};

use super::ApiConfig;

/// Runs both steps in Kotlin's order, each in its own transaction. A failure is logged and leaves that step's rows
/// as they were; the server still starts.
pub(super) fn before_serving(config: &ApiConfig) {
    let file = config.state.join(wordperch_store::DATABASE_FILE);
    if !file.exists() || wordperch_store::upgrade_interrupted(&config.state) {
        return;
    }
    let store = match wordperch_store::Store::open(&file) {
        Ok(store) => store,
        Err(error) => {
            tracing::warn!(%error, "the library's start-up steps could not open the database");
            return;
        }
    };
    let Some((aead, connection)) = served(config, &store) else {
        return;
    };
    let now = wordperch_accounts::now();
    match store.write(|tx| wordperch_accounts::kavita::move_keys_into_vault(tx, &aead, now)) {
        Ok(0) => {}
        Ok(moved) => tracing::info!(moved, "moved Kavita keys into readers' vaults"),
        Err(error) => tracing::warn!(%error, "Kavita keys could not be moved into readers' vaults"),
    }
    let Some(connection) = connection else { return };
    let filled =
        store.write(|tx| catalog::sync::fill_isbn13(tx, &connection).map_err(wordperch_store::StoreError::from));
    match filled {
        Ok(0) => {}
        Ok(filled) => tracing::info!(filled, "filled the ISBN-13 of catalogue entries"),
        Err(error) => tracing::warn!(%error, "the ISBN-13 of catalogue entries could not be filled"),
    }
}

/// `LibrarySetup.load`'s checks, in its order: the installation key and the first library's connection when Kotlin
/// would build the `Library`. The connection is `None` when only `WORDPERCH_KAVITA_URL` names the library: Kotlin
/// makes it then, empty, and Rust does when first asked ([`super::Api::serves_library`]).
fn served(
    config: &ApiConfig,
    store: &wordperch_store::Store,
) -> Option<(wordperch_crypto::tink::Aead, Option<String>)> {
    let existing = store
        .read(|db| source::active(db).map_err(wordperch_store::StoreError::from))
        .ok()?;
    let origin = existing
        .as_ref()
        .map(|s| s.origin.as_str())
        .or(config.kavita_url.as_deref())?;
    let base = source::origin(origin, config.identity.allow_http)?;
    let aead = wordperch_crypto::tink::read_key(config.key_file.as_deref()?).ok()?;
    wordperch_kavita::Kavita::new(&base, config.kavita_ca.as_deref()).ok()?;
    Some((aead, existing.map(|s| s.id)))
}

use crate::Services;
use wordperch_accounts_api::kavita::Kavita as _;
use wordperch_accounts_api::local::Local as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::source::SourceCalls as _;

use super::ApiConfig;

pub(super) fn before_serving<S: Services>(config: &ApiConfig) {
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
    keep_earlier_sessions::<S>(&store);
    let Some((aead, connection)) = served::<S>(config, &store) else {
        return;
    };
    move_keys::<S>(&store, &aead);
    if let Some(connection) = connection {
        fill_isbns::<S>(&store, &connection);
    }
}

fn keep_earlier_sessions<S: Services>(store: &wordperch_store::Store) {
    match store.write(S::AccountsLocal::keep_earlier_sessions) {
        Ok(0) => {}
        Ok(kept) => tracing::info!(kept, "kept sign-ins from before WordPerch accounts"),
        Err(error) => tracing::warn!(%error, "sign-ins from before WordPerch accounts could not be kept"),
    }
}

fn move_keys<S: Services>(store: &wordperch_store::Store, aead: &wordperch_crypto::tink::Aead) {
    let now = wordperch_store::now();
    match store.write(|tx| S::AccountsKavita::move_keys_into_vault(tx, aead, now)) {
        Ok(0) => {}
        Ok(moved) => tracing::info!(moved, "moved Kavita keys into readers' vaults"),
        Err(error) => tracing::warn!(%error, "Kavita keys could not be moved into readers' vaults"),
    }
}

fn fill_isbns<S: Services>(store: &wordperch_store::Store, connection: &str) {
    let filled =
        store.write(|tx| S::LibraryCatalogSync::fill_isbn13(tx, connection).map_err(wordperch_store::StoreError::from));
    match filled {
        Ok(0) => {}
        Ok(filled) => tracing::info!(filled, "filled the ISBN-13 of catalogue entries"),
        Err(error) => tracing::warn!(%error, "the ISBN-13 of catalogue entries could not be filled"),
    }
}

fn served<S: Services>(
    config: &ApiConfig,
    store: &wordperch_store::Store,
) -> Option<(wordperch_crypto::tink::Aead, Option<String>)> {
    let existing = store
        .read(|db| S::LibrarySource::active(db).map_err(wordperch_store::StoreError::from))
        .ok()?;
    let origin = existing
        .as_ref()
        .map(|s| s.origin.as_str())
        .or(config.kavita_url.as_deref())?;
    let base = S::LibrarySource::origin(origin, config.identity.allow_http)?;
    let aead = wordperch_crypto::tink::read_key(config.key_file.as_deref()?).ok()?;
    <S::KavitaClient as wordperch_kavita_api::client::Client>::new(&base, config.kavita_ca.as_deref()).ok()?;
    Some((aead, existing.map(|s| s.id)))
}

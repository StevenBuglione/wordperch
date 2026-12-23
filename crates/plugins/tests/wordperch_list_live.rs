#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::sync::Arc;

use common::Lab;
use serde_json::{Value, json};
use wordperch_contract::types::{MarketplaceGet, PluginChangeHow};
use wordperch_plugins::market::Market;
use wordperch_plugins::registry::{Error, Registries, WORDPERCH_LIST};
use wordperch_plugins::shelf::Shelf;

const HERE: &[&str] = &["127.0.0.1"];

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn refused(error: Error) -> (String, String) {
    match error {
        Error::Refused(failure) => (failure.code.to_owned(), failure.detail),
        Error::Store(error) => ("store".to_owned(), error.to_string()),
    }
}

fn registries(lab: &Lab) -> Registries {
    let registries = Registries::new(Arc::clone(&lab.store)).unwrap();
    match setting("WORDPERCH_LIST_ADDRESS") {
        Some(address) => {
            let keys: Vec<String> = serde_json::from_str(&setting("WORDPERCH_LIST_KEYS").unwrap()).unwrap();
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            registries.pinning_for_tests(&address, HERE, &keys).unwrap()
        }
        None => registries.browsing_wordperch().unwrap(),
    }
}

async fn read(lab: &Lab) -> Result<Value, Error> {
    let registries = registries(lab);
    let shelf = Shelf::new(None, &[]);
    let market = Market::with_shelf(Arc::clone(&lab.store), lab.host.clone(), registries.clone(), shelf);
    market.refresh_blocks().await?;
    let listing = registries.listing("wordperch", &lab.host).await?;
    let mut plugins = Vec::new();
    for entry in listing.plugins {
        let request = MarketplaceGet {
            version: entry.version.clone(),
            permissions: entry.permissions,
            registry: Some("wordperch".to_owned()),
            terms: None,
            allow: false,
        };
        let said = match market.get(&entry.id, &request, PluginChangeHow::Owner).await {
            Ok(_) => "installed".to_owned(),
            Err(error) => refused(error).0,
        };
        plugins.push(json!({"id": entry.id, "version": entry.version, "said": said}));
    }
    Ok(json!({"address": listing.registry.url, "plugins": plugins}))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "tools/release/plugin-list check runs this against the public list, and its rehearsal against its own"]
async fn a_server_reads_the_list_without_an_account() {
    let lab = Lab::new(|_| {});
    wordperch_plugins::reviewed::set_developer(&lab.store, false).unwrap();
    let said = read(&lab).await.unwrap_or_else(|error| {
        let (code, detail) = refused(error);
        json!({"address": WORDPERCH_LIST, "plugins": [], "refused": code, "detail": detail})
    });
    std::fs::write(setting("WORDPERCH_LIST_RESULT").unwrap(), said.to_string()).unwrap();
}

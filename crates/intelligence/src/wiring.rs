use std::sync::Arc;

use wordperch_accounts_api::vault::Vault;
use wordperch_agents::host::AgentHost;
use wordperch_harness_api::Harnesses;
use wordperch_intelligence_api::providers::turns::Turns;
use wordperch_store::{Sqlite, Store};

use crate::catalog::{Fetch, OpenRouterList};
use crate::openrouter::Addresses;
use crate::providers::accounts::{Accounts, Wiring};
use crate::providers::hosting::Hosting;
use crate::providers::keys::Keys;
use crate::providers::opencode;
use crate::providers::router::{self, AeadFn};

const TRUST_STORE: &str = "/etc/ssl/certs/ca-certificates.crt";

pub fn accounts<V: Vault<Sqlite>>(
    store: Arc<Store>,
    aead: AeadFn,
    host: Option<&Arc<AgentHost>>,
    harnesses: Arc<dyn Harnesses>,
    openrouter_api: String,
    turns: Arc<dyn Turns>,
) -> Accounts {
    let hosting = host.map_or_else(Hosting::unavailable, |host| Hosting::of(host, harnesses, turns));
    let env = |name: &str| std::env::var(name).ok();
    let trust = env("WORDPERCH_OPENCODE_TRUST_STORE").unwrap_or_else(|| TRUST_STORE.to_owned());
    let wiring = Wiring {
        store,
        aead,
        relay: opencode::bundled_relay(hosting.runtime.clone(), trust.into()),
        hosting,
        openrouter_api,
        keys: Keys::of::<V>(),
    };
    Accounts::new(&env, wiring)
}

#[must_use]
pub fn openrouter_list() -> OpenRouterList {
    let var = |name: &str| std::env::var(name).ok();
    let fetch: Fetch = match Addresses::read(&var) {
        Ok(addresses) => router::catalogue(addresses.models),
        Err(_) => Box::new(|| Box::pin(async { None })),
    };
    OpenRouterList::new(fetch)
}

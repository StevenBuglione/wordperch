use std::sync::Arc;

use wordperch_accounts_api::vault::Vault;
use wordperch_agents::host::AgentHost;
use wordperch_harness_api::Harnesses;
use wordperch_providers_api::accounts::Setup;
use wordperch_store::{Sqlite, Store};

use crate::accounts::{Accounts, Wiring};
use crate::codex::REVOKE;
use crate::hosting::Hosting;
use crate::keys::Keys;
use crate::opencode;
use crate::readers::Begun;
use crate::router::{self, AeadFn};
use crate::settings::Settings;
use wordperch_intelligence_api::Hosts;
use wordperch_intelligence_api::openrouter::Addresses;
use wordperch_intelligence_api::preferences::PreferencesCalls;
use wordperch_intelligence_api::settings::SettingsCalls;
use wordperch_providers_api::catalog::Fetch;

const TRUST_STORE: &str = "/etc/ssl/certs/ca-certificates.crt";

pub fn accounts<V, I>(
    store: Arc<Store>,
    aead: AeadFn,
    host: Option<&Arc<AgentHost>>,
    harnesses: Arc<dyn Harnesses>,
    setup: Setup<'_, Accounts>,
) -> Accounts
where
    V: Vault<Sqlite>,
    I: Hosts<Sqlite> + SettingsCalls<Sqlite, I> + PreferencesCalls<Sqlite, I>,
{
    let hosting = host.map_or_else(Hosting::unavailable, |host| Hosting::of(host, harnesses, setup.turns));
    let env = |name: &str| std::env::var(name).ok();
    let trust = env("WORDPERCH_OPENCODE_TRUST_STORE").unwrap_or_else(|| TRUST_STORE.to_owned());
    let wiring = Wiring {
        store,
        aead,
        relay: opencode::bundled_relay(hosting.runtime.clone(), trust.into()),
        hosting,
        openrouter_api: setup.openrouter_api,
        codex_revoke: env("WORDPERCH_CODEX_REVOKE").unwrap_or_else(|| REVOKE.to_owned()),
        keys: Keys::of::<V>(),
        settings: Settings::of::<I>(),
        may_use_ai: setup.may_use_ai,
        begun: setup.earlier.map_or_else(Begun::default, Accounts::begun),
    };
    Accounts::new(&env, wiring)
}

pub fn openrouter_models() -> Fetch {
    let var = |name: &str| std::env::var(name).ok();
    match Addresses::read(&var) {
        Ok(addresses) => router::catalogue(addresses.models),
        Err(_) => Box::new(|| Box::pin(async { None })),
    }
}

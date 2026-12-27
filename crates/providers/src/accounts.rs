use std::sync::{Arc, Mutex, PoisonError};

use wordperch_accounts_api::vault;
use wordperch_agents::recipes::programs::PROGRAMS;
use wordperch_agents::supervisor::ImageFn;
use wordperch_harness_api::{ProgramSignIn, Supplied};
use wordperch_store::Store;

use super::claude::ClaudeProvider;
use super::codex::{CodexProvider, Vault};
use super::hosting::Hosting;
use super::keys::VaultKeys;
use super::opencode::{OpenCodeProvider, ReaderRoute};
use super::plugged::PluggedProvider;
use super::readers::{Begun, ExplainFn, OperatorFn, PrecheckFn, ReaderProviders};
use super::router::{self, AeadFn, Decimal, OpenRouter, Retention, RouterRoute};
use super::routes::{self, AccountRoute};
use super::{Failure, Problem, Text};
use crate::settings::{self, ReaderOpenCode, Settings};
use wordperch_intelligence_api::preferences::Preferences;

mod questions;
mod voices;

pub const CODEX_NOT_FOR_YOU: &str = "Not available for your account yet. Only the person who runs this server can use \
     their ChatGPT plan here until OpenAI says how other people's accounts may run on a shared server.";
pub const OPENCODE_COST: &str = "With Free models only on, only free models answer and your key pays nothing. \
     Turned off, a paid model may answer from your own OpenRouter credits, within the limits you set.";
pub const OPENCODE_DATA: &str = "Your server sends the passage you choose and your question to \
     OpenRouter and the model's provider. Free models may keep and use what you send to improve their service.";
pub const FREE_BUSY: &str = "openrouter_free_busy";
pub const FREE_TERMS_REQUIRED: &str = "openrouter_free_consent_required";

pub use wordperch_providers_api::accounts::NotForFn;
pub type Entry = wordperch_providers_api::accounts::Entry<wordperch_store::Sqlite, crate::Providers>;

#[derive(Clone)]
pub struct Wiring {
    pub store: Arc<Store>,
    pub aead: AeadFn,
    pub hosting: Hosting,
    pub openrouter_api: String,
    pub relay: ImageFn,
    pub keys: super::keys::Keys,
    pub settings: Settings,
    pub begun: Begun,
}

impl std::fmt::Debug for Wiring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Wiring")
    }
}

fn permitted(settings: Settings, db: &rusqlite::Connection, all: Vec<Entry>) -> wordperch_store::Result<Vec<Entry>> {
    let mut kept = Vec::new();
    for entry in all {
        if allowed(settings, db, &entry.id)? {
            kept.push(entry);
        }
    }
    Ok(kept)
}

pub fn allowed(settings: Settings, db: &rusqlite::Connection, id: &str) -> wordperch_store::Result<bool> {
    Ok(match id {
        "claude" => (settings.claude_readers)(db)?,
        "codex" => (settings.codex_operator)(db)?.is_some(),
        _ => true,
    })
}

pub fn from_environment(env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Vec<Entry> {
    environment(env, wiring).entries
}

struct Listed {
    entries: Vec<Entry>,
    claude: Option<ClaudeProvider>,
    codex: Option<CodexProvider>,
    open_router: Option<String>,
}

const ONCE_CONNECTED: [&str; 2] = ["claude", "codex"];

fn environment(env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Listed {
    let mut listed = named(env);
    if wiring.hosting.harnesses.connected().is_some() {
        for id in ONCE_CONNECTED {
            if !listed.iter().any(|known| known == id) {
                listed.push(id.to_owned());
            }
        }
    }
    offered(&listed, env, wiring)
}

fn named(env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let named: Vec<String> = env("WORDPERCH_AI_PROVIDERS")
        .unwrap_or_default()
        .split(',')
        .map(|n| wordperch_core::utf16::trim(n).to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    let mut listed: Vec<String> = Vec::new();
    for name in &named {
        if listed.contains(name) {
            off(
                "WORDPERCH_AI_PROVIDERS",
                "WORDPERCH_AI_PROVIDERS lists a provider twice.",
            );
        } else {
            listed.push(name.clone());
        }
    }
    listed
}

fn offered(listed: &[String], env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Listed {
    let mut entries = Vec::new();
    let mut voice = None;
    let mut claude = None;
    let mut open_router = None;
    for id in listed {
        match id.as_str() {
            "openrouter" => match RouterRoute::from_env(env) {
                Ok(route) => {
                    entries.push(readers_open_code(wiring, Some(&route)));
                    open_router = Some(route.model);
                }
                Err(reason) => off(id, &reason),
            },
            "claude" => {
                let (entry, provider) = claude_entry(wiring);
                entries.push(entry);
                claude = Some(provider);
            }
            "codex" => {
                let (entry, provider) = codex_entry(wiring);
                entries.push(entry);
                voice = Some(provider);
            }
            "openai" => off(
                id,
                &format!("WORDPERCH_AI_PROVIDERS can't include openai yet. {OPENAI_WAITING}"),
            ),
            other => off(other, &format!("WORDPERCH_AI_PROVIDERS: unknown provider {other}.")),
        }
    }
    Listed {
        entries,
        claude,
        codex: voice,
        open_router,
    }
}

pub const OPENAI_WAITING: &str = "OpenAI API keys run only once their route qualifies (#170).";

fn off(provider: &str, reason: &str) {
    tracing::warn!(provider, reason, "AI stays off for this provider");
}

pub fn claude(wiring: &Wiring) -> Entry {
    claude_entry(wiring).0
}

fn claude_entry(wiring: &Wiring) -> (Entry, ClaudeProvider) {
    let provider = ClaudeProvider::new(wiring.hosting.clone(), super::claude::Times::default());
    let connections = ReaderProviders::new(Arc::new(provider.clone()))
        .remembering(&wiring.store)
        .continuing(&wiring.begun);
    (
        entry("claude", "Claude", "claude.ai", connections, "paste_code"),
        provider,
    )
}

pub fn codex(wiring: &Wiring) -> Entry {
    codex_entry(wiring).0
}

fn codex_entry(wiring: &Wiring) -> (Entry, CodexProvider) {
    let vault = Vault::new(
        Arc::clone(&wiring.store),
        Arc::clone(&wiring.aead),
        wiring.keys,
        wiring.settings,
    );
    let provider = CodexProvider::new(wiring.hosting.clone(), vault, None, super::codex::Times::default());
    let store = Arc::clone(&wiring.store);
    let kept = wiring.settings.codex_operator;
    let operator: OperatorFn =
        Arc::new(move |reader: &str| store.read(kept).ok().flatten().is_some_and(|o| o == reader));
    let check = Arc::clone(&operator);
    let connections = ReaderProviders::new(Arc::new(provider.clone()))
        .operator(operator)
        .remembering(&wiring.store)
        .continuing(&wiring.begun);
    let entry = Entry {
        slot: Some(vault::CODEX),
        not_for: Arc::new(move |reader: &str| (!check(reader)).then_some(CODEX_NOT_FOR_YOU)),
        ..entry("codex", "ChatGPT", "auth.openai.com", connections, "device_code")
    };
    (entry, provider)
}

fn entry(
    id: impl Into<Text>,
    label: impl Into<Text>,
    domain: impl Into<Text>,
    connections: ReaderProviders,
    method: &'static str,
) -> Entry {
    Entry {
        id: id.into(),
        label: label.into(),
        domain: domain.into(),
        connections: Arc::new(connections),
        method,
        slot: None,
        not_for: Arc::new(|_| None),
        harness: None,
        cost: None,
        data_handling: None,
    }
}

fn plugged(wiring: &Wiring, supplied: &Arc<Supplied>) -> Plugged {
    let supply = &supplied.supply;
    let provider = PluggedProvider::new(
        wiring.hosting.clone(),
        Arc::clone(supplied),
        super::plugged::Times::default(),
    );
    let agreements = super::agreements::of(supply).map(|disclosure| super::agreements::Agreements {
        disclosure,
        store: Arc::clone(&wiring.store),
    });
    let connections = ReaderProviders::new(Arc::new(provider.clone()))
        .remembering(&wiring.store)
        .agreeing(agreements);
    let method = match supply.sign_in {
        ProgramSignIn::PasteCode { .. } => "paste_code",
        ProgramSignIn::None | ProgramSignIn::DeviceCode { .. } => "device_code",
    };
    let domain = supply.sign_in.host().or_else(|| {
        let rest = supply.terms.strip_prefix("https://")?;
        rest.split('/').next()
    });
    let entry = entry(
        supplied.id.clone(),
        supply.name.clone(),
        domain.unwrap_or_default().to_owned(),
        connections,
        method,
    );
    (entry, provider)
}

pub fn from_settings(open_code: &ReaderOpenCode, wiring: &Wiring) -> Vec<Entry> {
    if open_code.on {
        vec![readers_open_code(wiring, None)]
    } else {
        Vec::new()
    }
}

pub fn readers_open_code(wiring: &Wiring, named: Option<&RouterRoute>) -> Entry {
    let keys: Arc<dyn router::ReaderKeys> = Arc::new(VaultKeys::new(
        Arc::clone(&wiring.store),
        Arc::clone(&wiring.aead),
        wiring.keys,
    ));
    let routes = Routes {
        keys,
        api: wiring.openrouter_api.clone(),
        named: named.cloned(),
        store: Arc::clone(&wiring.store),
        settings: wiring.settings,
    };
    let first = routes.owner().free_model;
    let first = if settings::is_free_model(&first) {
        first
    } else {
        settings::DEFAULT_FREE_MODEL.to_owned()
    };
    let base = routes.free(&first).unwrap_or_else(|_| routes.any_free());
    let for_reader: ReaderRoute = {
        let routes = routes.clone();
        Arc::new(move |reader: String, model: Option<String>| {
            let routes = routes.clone();
            Box::pin(async move { routes.for_reader(&reader, model.as_deref()) })
        })
    };
    let provider = OpenCodeProvider::new(
        base,
        wiring.hosting.clone(),
        Arc::clone(&wiring.relay),
        Some(for_reader),
    );
    let precheck: PrecheckFn = {
        let routes = routes.clone();
        Arc::new(move |reader: &str| refusal(&routes.owner(), &routes.preferences(reader)))
    };
    let explain: ExplainFn = Arc::new(move |reader: &str, reason: &'static str| {
        if reason == "openrouter_quota" && routes.preferences(reader).open_router_free_only {
            FREE_BUSY
        } else {
            reason
        }
    });
    let connections = ReaderProviders::new(Arc::new(provider))
        .remembering(&wiring.store)
        .continuing(&wiring.begun)
        .precheck(precheck)
        .explain(explain);
    Entry {
        slot: Some(vault::OPENROUTER),
        harness: Some("opencode".into()),
        cost: Some(OPENCODE_COST.into()),
        data_handling: Some(OPENCODE_DATA.into()),
        ..entry("openrouter", "OpenRouter", "openrouter.ai", connections, "api_key")
    }
}

fn refusal(owner: &ReaderOpenCode, preferences: &Preferences) -> Option<&'static str> {
    if !preferences.open_router_free_only {
        None
    } else if preferences.open_router_free_accepted_at.is_none() {
        Some(FREE_TERMS_REQUIRED)
    } else if free_model_for(owner, preferences).is_none() {
        Some(FREE_BUSY)
    } else {
        None
    }
}

fn free_model_for(owner: &ReaderOpenCode, preferences: &Preferences) -> Option<String> {
    if !preferences.open_router_free_only {
        return None;
    }
    preferences
        .open_router_free_model
        .clone()
        .filter(|m| settings::is_free_model(m))
        .or_else(|| Some(owner.free_model.clone()).filter(|m| settings::is_free_model(m)))
}

#[derive(Clone)]
struct Routes {
    keys: Arc<dyn router::ReaderKeys>,
    api: String,
    named: Option<RouterRoute>,
    store: Arc<Store>,
    settings: Settings,
}

impl Routes {
    fn owner(&self) -> ReaderOpenCode {
        match &self.named {
            Some(route) => ReaderOpenCode {
                on: true,
                free_model: route.model.clone(),
                fixed: true,
            },
            None => self
                .store
                .read(self.settings.reader_open_code)
                .unwrap_or(ReaderOpenCode {
                    on: false,
                    free_model: settings::DEFAULT_FREE_MODEL.to_owned(),
                    fixed: false,
                }),
        }
    }

    fn preferences(&self, reader: &str) -> Preferences {
        self.store
            .read(|db| (self.settings.preferences)(db, reader))
            .map_or_else(|_| Preferences::default(), |stored| stored.settings)
    }

    fn router(&self, route: RouterRoute, free_only: bool) -> OpenRouter {
        OpenRouter::new(Arc::clone(&self.keys), route, &self.api, free_only)
    }

    fn free(&self, model: &str) -> Result<OpenRouter, Failure> {
        let route = match &self.named {
            Some(named) if named.model == model => {
                RouterRoute::new(model, &named.endpoint, named.ceiling_usd, Retention::FreeSample)
            }
            _ => RouterRoute::new(model, router::ANY, free_ceiling(), Retention::FreeSample),
        };
        route
            .map(|route| self.router(route, true))
            .map_err(|why| Failure::with(Problem::Unsupported, why))
    }

    fn any_free(&self) -> OpenRouter {
        let route = RouterRoute {
            model: settings::DEFAULT_FREE_MODEL.to_owned(),
            endpoint: router::ANY.to_owned(),
            ceiling_usd: free_ceiling(),
            retention: Retention::FreeSample,
        };
        self.router(route, true)
    }

    fn zero_retention(&self, model: &str) -> Result<OpenRouter, Failure> {
        let ceiling = self
            .named
            .as_ref()
            .map_or_else(|| Decimal::from_int(1), |n| n.ceiling_usd);
        RouterRoute::new(model, router::ANY, ceiling, Retention::ZeroData)
            .map(|route| self.router(route, false))
            .map_err(|why| Failure::with(Problem::Unsupported, why))
    }

    fn for_reader(&self, reader: &str, model: Option<&str>) -> Result<OpenRouter, Failure> {
        let settings = self.preferences(reader);
        let owner = self.owner();
        match model {
            Some(model) if settings::is_free_model(model) => self.free(model),
            Some(_) if settings.open_router_free_only => {
                Err(Failure::with(Problem::Unsupported, "only free models run here"))
            }
            Some(model) => self.zero_retention(model),
            None => {
                if let Some(free) = free_model_for(&owner, &settings) {
                    return self.free(&free);
                }
                let chosen = settings
                    .open_router_free_model
                    .filter(|m| settings::is_free_model(m))
                    .unwrap_or(owner.free_model);
                self.zero_retention(chosen.strip_suffix(":free").unwrap_or(&chosen))
            }
        }
    }
}

fn free_ceiling() -> Decimal {
    Decimal::parse("0.01").unwrap_or(Decimal::ZERO)
}

type Plugged = (Entry, PluggedProvider);

pub struct Accounts {
    wiring: Wiring,
    listed: Vec<Entry>,
    added: Vec<Entry>,
    lists_openrouter: bool,
    owner: Mutex<Option<(ReaderOpenCode, Vec<Entry>)>>,
    claude: Option<ClaudeProvider>,
    voice: Option<CodexProvider>,
    named: Option<String>,
    plugged: Mutex<Vec<(Arc<Supplied>, Plugged)>>,
}

impl std::fmt::Debug for Accounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Accounts")
    }
}

impl Accounts {
    pub fn new(env: &dyn Fn(&str) -> Option<String>, wiring: Wiring) -> Self {
        let Listed {
            entries: listed,
            claude,
            codex: voice,
            open_router: named,
        } = environment(env, &wiring);
        let lists_openrouter = listed.iter().any(|e| e.id == "openrouter");
        Self {
            wiring,
            listed,
            added: Vec::new(),
            lists_openrouter,
            owner: Mutex::new(None),
            claude,
            voice,
            named,
            plugged: Mutex::default(),
        }
    }

    pub fn begun(&self) -> Begun {
        self.wiring.begun.clone()
    }

    #[must_use]
    pub fn adding(mut self, entry: Entry) -> Self {
        self.added.push(entry);
        self
    }

    pub fn voice(&self) -> Option<&CodexProvider> {
        self.voice.as_ref().filter(|_| self.connected("codex"))
    }

    fn connected(&self, id: &str) -> bool {
        let Some(programs) = self.wiring.hosting.harnesses.connected() else {
            return true;
        };
        PROGRAMS
            .iter()
            .any(|program| program.provider == id && programs.iter().any(|connected| *connected == program.id))
    }

    fn plugged(&self) -> Vec<Entry> {
        let mut held = self.plugged.lock().unwrap_or_else(PoisonError::into_inner);
        let supplied = self.wiring.hosting.harnesses.supplied().into_iter();
        *held = supplied
            .map(|supplied| {
                let kept = held.iter().find(|(known, _)| *known == supplied);
                let made = kept.map_or_else(|| plugged(&self.wiring, &supplied), |(_, made)| made.clone());
                (supplied, made)
            })
            .collect();
        held.iter().map(|(_, (entry, _))| entry.clone()).collect()
    }

    fn program(&self, id: &str) -> Option<PluggedProvider> {
        let held = self.plugged.lock().unwrap_or_else(PoisonError::into_inner);
        let found = held.iter().find(|(supplied, _)| supplied.id == id);
        found.map(|(_, (_, provider))| provider.clone())
    }

    fn all(&self) -> wordperch_store::Result<Vec<Entry>> {
        let mut entries = self.listed.clone();
        entries.retain(|entry| self.connected(&entry.id));
        entries.extend(self.added.iter().cloned());
        entries.extend(self.plugged());
        if self.lists_openrouter || !self.connected("openrouter") {
            return Ok(entries);
        }
        let choice = self.wiring.store.read(self.wiring.settings.reader_open_code)?;
        let mut owner = self.owner.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = owner.as_ref().is_none_or(|(held, _)| *held != choice);
        if fresh {
            *owner = Some((choice.clone(), from_settings(&choice, &self.wiring)));
        }
        if let Some((_, extra)) = owner.as_ref() {
            entries.extend(extra.iter().cloned());
        }
        Ok(entries)
    }

    pub fn entries(&self) -> wordperch_store::Result<Vec<Entry>> {
        let all = self.all()?;
        self.wiring.store.read(|db| permitted(self.wiring.settings, db, all))
    }

    fn free_model(&self) -> wordperch_store::Result<String> {
        let chosen = self.wiring.store.read(self.wiring.settings.reader_open_code)?;
        Ok(chosen.free_model)
    }

    pub fn routes(&self) -> wordperch_store::Result<Vec<Arc<AccountRoute>>> {
        let mut routes = Vec::new();
        for entry in self.entries()? {
            let route = match entry.id.as_ref() {
                "claude" => match &self.claude {
                    Some(provider) => routes::claude(entry, provider),
                    None => continue,
                },
                "codex" => match &self.voice {
                    Some(provider) => routes::codex(entry, provider),
                    None => continue,
                },
                "openrouter" => {
                    let model = match &self.named {
                        Some(model) => model.clone(),
                        None => self.free_model()?,
                    };
                    routes::open_router(entry, model)
                }
                id => match self.program(id) {
                    Some(provider) => routes::plugged(entry, &provider),
                    None => routes::plain(entry),
                },
            };
            routes.push(Arc::new(route));
        }
        Ok(routes)
    }

    pub fn get(&self, id: &str) -> wordperch_store::Result<Entry> {
        self.entries()?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or(wordperch_store::Error::Failure("ai_provider_not_found"))
    }
}

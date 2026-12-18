//! The AI accounts readers may connect on this server (Kotlin `AccountRoutes.fromEnvironment`/`fromSettings` and
//! `AiSignIns`): the operator's list in `WORDPERCH_AI_PROVIDERS`, then, when that doesn't list OpenRouter, readers'
//! OpenCode as the owner turned it on in Admin. None are on by default. Each entry holds core's side of the
//! provider's reader accounts ([`ReaderProviders`]), so sign-ins, handoffs and the one task per reader hold across
//! every route that reaches it.

use std::sync::{Arc, Mutex, PoisonError};

use wordperch_accounts::vault::{self, Slot};
use wordperch_agents::supervisor::ImageFn;
use wordperch_store::Store;

use super::claude::ClaudeProvider;
use super::codex::{CodexProvider, Vault};
use super::hosting::Hosting;
use super::opencode::{OpenCodeProvider, ReaderRoute};
use super::readers::{ExplainFn, OperatorFn, PrecheckFn, ReaderProviders};
use super::router::{self, AeadFn, Decimal, OpenRouter, Retention, RouterRoute, VaultKeys};
use super::routes::{self, AccountRoute};
use super::{Failure, Identity, Problem};
use crate::settings::{self, ReaderOpenCode};

/// Why a reader who doesn't operate the server can't connect ChatGPT through Codex yet (#170).
pub const CODEX_NOT_FOR_YOU: &str = "Not available for your account yet. Only the person who runs this server can use \
     their ChatGPT plan here until OpenAI says how other people's accounts may run on a shared server.";
/// What a reader's OpenRouter key through OpenCode costs, while Free models only is on by default.
pub const OPENCODE_COST: &str = "With Free models only on, OpenCode uses free models and your key pays nothing. \
     Turned off, a paid model may answer from your own OpenRouter credits, within the limits you set.";
/// What a reader's OpenRouter key through OpenCode sends.
pub const OPENCODE_DATA: &str = "OpenCode on your server sends the passage you choose and your question to \
     OpenRouter and the model's provider. Free models may keep and use what you send to improve their service.";
/// Free models are busy: a rate limit, or no free endpoint up. Nothing ran.
pub const FREE_BUSY: &str = "openrouter_free_busy";
/// The reader hasn't accepted free models' terms, or withdrew it.
pub const FREE_TERMS_REQUIRED: &str = "openrouter_free_consent_required";

/// Why a reader can't connect a listed provider, or `None` when they can.
pub type NotForFn = Arc<dyn Fn(&str) -> Option<&'static str> + Send + Sync>;

/// One provider a reader may connect (Kotlin `AiSignIns.Entry`).
#[derive(Clone)]
pub struct Entry {
    pub id: &'static str,
    pub label: &'static str,
    /// Where the reader signs in.
    pub domain: &'static str,
    pub connections: Arc<ReaderProviders>,
    /// `device_code`, `paste_code` or `api_key`.
    pub method: &'static str,
    /// Where the vault keeps this reader's token or key, when it keeps one.
    pub slot: Option<Slot>,
    pub not_for: NotForFn,
    /// The harness that runs this account's requests, such as `opencode`.
    pub harness: Option<&'static str>,
    pub cost: Option<&'static str>,
    pub data_handling: Option<&'static str>,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({})", self.id)
    }
}

/// What the providers are built from: the store, the vault's key, the agent host and OpenRouter's API.
#[derive(Clone)]
pub struct Wiring {
    pub store: Arc<Store>,
    pub aead: AeadFn,
    pub hosting: Hosting,
    /// OpenRouter's API root (`WORDPERCH_OPENROUTER_BASE` in tests).
    pub openrouter_api: String,
    pub relay: ImageFn,
}

impl std::fmt::Debug for Wiring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Wiring")
    }
}

/// Whether readers may use `id` now (`ServerSettings.aiAllowed`): Claude by the owner's switch, Codex while an
/// operator is named, the others as listed.
pub fn allowed(db: &rusqlite::Connection, id: &str) -> wordperch_accounts::Result<bool> {
    Ok(match id {
        "claude" => settings::value(db, "ai.claude_readers")?.as_deref() == Some("true"),
        "codex" => settings::codex_operator(db)?.is_some(),
        _ => true,
    })
}

/// The entries the environment lists, in its order. A provider whose settings are wrong stays off with its reason,
/// and the others still run.
pub fn from_environment(env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Vec<Entry> {
    environment(env, wiring).entries
}

/// What the environment lists: its entries, the Codex provider when it lists Codex, and the free model of the
/// operator's own OpenRouter route.
struct Listed {
    entries: Vec<Entry>,
    codex: Option<CodexProvider>,
    open_router: Option<String>,
}

/// [`from_environment`], with the Codex provider its entry runs when the environment lists Codex: the operator's
/// voice uses the same one, so the plan and the voice share each reader's single step (Kotlin `voice`).
fn environment(env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Listed {
    let named: Vec<String> = env("WORDPERCH_AI_PROVIDERS")
        .unwrap_or_default()
        .split(',')
        .map(|n| wordperch_domain::kotlin::trim(n).to_lowercase())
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
    let mut entries = Vec::new();
    let mut voice = None;
    let mut open_router = None;
    for id in &listed {
        match id.as_str() {
            "openrouter" => match RouterRoute::from_env(env) {
                Ok(route) => {
                    entries.push(readers_open_code(wiring, Some(&route)));
                    open_router = Some(route.model);
                }
                Err(reason) => off(id, &reason),
            },
            "claude" => entries.push(claude(wiring)),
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
        codex: voice,
        open_router,
    }
}

/// Why the `openai` provider may be listed but can't serve a reader yet (Kotlin `AccountRoutes.waiting`).
pub const OPENAI_WAITING: &str = "OpenAI API keys run only once their route qualifies (#170).";

fn off(provider: &str, reason: &str) {
    tracing::warn!(provider, reason, "AI stays off for this provider");
}

/// Readers' Claude plans (#175): paste-code sign-in, run in the agent runtime.
pub fn claude(wiring: &Wiring) -> Entry {
    let provider = ClaudeProvider::new(wiring.hosting.clone(), super::claude::Times::default());
    entry(
        "claude",
        "Claude",
        "claude.ai",
        ReaderProviders::new(Arc::new(provider), Identity::Claude),
        "paste_code",
    )
}

/// The operator's own ChatGPT plan through Codex (#170), for the reader the owner's switch names.
pub fn codex(wiring: &Wiring) -> Entry {
    codex_entry(wiring).0
}

/// [`codex`], with the provider it runs.
fn codex_entry(wiring: &Wiring) -> (Entry, CodexProvider) {
    let vault = Vault::new(Arc::clone(&wiring.store), Arc::clone(&wiring.aead));
    let provider = CodexProvider::new(wiring.hosting.clone(), vault, None, super::codex::Times::default());
    let store = Arc::clone(&wiring.store);
    let operator: OperatorFn = Arc::new(move |reader: &str| {
        store
            .read(settings::codex_operator)
            .ok()
            .flatten()
            .is_some_and(|o| o == reader)
    });
    let check = Arc::clone(&operator);
    let connections = ReaderProviders::new(Arc::new(provider.clone()), Identity::ChatGpt).operator(operator);
    let entry = Entry {
        slot: Some(vault::CODEX),
        not_for: Arc::new(move |reader: &str| (!check(reader)).then_some(CODEX_NOT_FOR_YOU)),
        ..entry("codex", "ChatGPT", "auth.openai.com", connections, "device_code")
    };
    (entry, provider)
}

fn entry(
    id: &'static str,
    label: &'static str,
    domain: &'static str,
    connections: ReaderProviders,
    method: &'static str,
) -> Entry {
    Entry {
        id,
        label,
        domain,
        connections: Arc::new(connections),
        method,
        slot: None,
        not_for: Arc::new(|_| None),
        harness: None,
        cost: None,
        data_handling: None,
    }
}

/// The owner's choice in Admin → AI, when the environment doesn't list OpenRouter (`fromSettings`).
pub fn from_settings(open_code: &ReaderOpenCode, wiring: &Wiring) -> Vec<Entry> {
    if open_code.on {
        vec![readers_open_code(wiring, None)]
    } else {
        Vec::new()
    }
}

/// Readers' OpenRouter keys through OpenCode (#157, #207). `named` is the operator's own route from the
/// environment, which fixes the free model; otherwise the owner's choice is read on every request.
pub fn readers_open_code(wiring: &Wiring, named: Option<&RouterRoute>) -> Entry {
    let keys: Arc<dyn router::ReaderKeys> =
        Arc::new(VaultKeys::new(Arc::clone(&wiring.store), Arc::clone(&wiring.aead)));
    let routes = Routes {
        keys,
        api: wiring.openrouter_api.clone(),
        named: named.cloned(),
        store: Arc::clone(&wiring.store),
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
    let connections = ReaderProviders::new(Arc::new(provider), Identity::OpenRouter)
        .precheck(precheck)
        .explain(explain);
    Entry {
        slot: Some(vault::OPENROUTER),
        harness: Some("opencode"),
        cost: Some(OPENCODE_COST),
        data_handling: Some(OPENCODE_DATA),
        ..entry("openrouter", "OpenRouter", "openrouter.ai", connections, "api_key")
    }
}

/// `ReaderOpenCode.refusal`: why a reader's key can't run a task through OpenCode now.
fn refusal(owner: &ReaderOpenCode, preferences: &crate::preferences::Preferences) -> Option<&'static str> {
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

/// `ReaderOpenCode.freeModelFor`.
fn free_model_for(owner: &ReaderOpenCode, preferences: &crate::preferences::Preferences) -> Option<String> {
    if !preferences.open_router_free_only {
        return None;
    }
    preferences
        .open_router_free_model
        .clone()
        .filter(|m| settings::is_free_model(m))
        .or_else(|| Some(owner.free_model.clone()).filter(|m| settings::is_free_model(m)))
}

/// Each reader's OpenRouter route, from their own settings and the owner's.
#[derive(Clone)]
struct Routes {
    keys: Arc<dyn router::ReaderKeys>,
    api: String,
    named: Option<RouterRoute>,
    store: Arc<Store>,
}

impl Routes {
    fn owner(&self) -> ReaderOpenCode {
        match &self.named {
            Some(route) => ReaderOpenCode {
                on: true,
                free_model: route.model.clone(),
                fixed: true,
            },
            None => self.store.read(settings::reader_open_code).unwrap_or(ReaderOpenCode {
                on: false,
                free_model: settings::DEFAULT_FREE_MODEL.to_owned(),
                fixed: false,
            }),
        }
    }

    fn preferences(&self, reader: &str) -> crate::preferences::Preferences {
        self.store
            .read(|db| crate::preferences::read(db, reader))
            .map_or_else(|_| crate::preferences::Preferences::default(), |stored| stored.settings)
    }

    fn router(&self, route: RouterRoute, free_only: bool) -> OpenRouter {
        OpenRouter::new(Arc::clone(&self.keys), route, &self.api, free_only)
    }

    /// A free model: the operator's own on its named endpoint and ceiling, any other on its first free endpoint.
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

    /// A paid model, zero-retention only, within the operator's ceiling if one is named.
    fn zero_retention(&self, model: &str) -> Result<OpenRouter, Failure> {
        let ceiling = self
            .named
            .as_ref()
            .map_or_else(|| Decimal::from_int(1), |n| n.ceiling_usd);
        RouterRoute::new(model, router::ANY, ceiling, Retention::ZeroData)
            .map(|route| self.router(route, false))
            .map_err(|why| Failure::with(Problem::Unsupported, why))
    }

    /// `ReaderRoute` for one answer: a picked free model on its free endpoint, a picked paid one only once the
    /// reader turned Free models only off, otherwise their own free model or the owner's.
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

/// The accounts readers may connect now: the environment's list, then the owner's, rebuilt only when the owner's
/// choice changes (a sign-in under way on the old entries simply ends, as Kotlin's `refreshAccounts`).
pub struct Accounts {
    wiring: Wiring,
    listed: Vec<Entry>,
    lists_openrouter: bool,
    owner: Mutex<Option<(ReaderOpenCode, Vec<Entry>)>>,
    voice: Option<CodexProvider>,
    /// The free model of the operator's own OpenRouter route, when the environment lists OpenRouter.
    named: Option<String>,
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
            codex: voice,
            open_router: named,
        } = environment(env, &wiring);
        let lists_openrouter = listed.iter().any(|e| e.id == "openrouter");
        Self {
            wiring,
            listed,
            lists_openrouter,
            owner: Mutex::new(None),
            voice,
            named,
        }
    }

    /// The operator's ChatGPT voice through Codex (#170), when the environment lists Codex: the provider of its
    /// entry, so the plan and the voice share each reader's single step.
    pub fn voice(&self) -> Option<&CodexProvider> {
        self.voice.as_ref()
    }

    /// Every entry the operator or owner lists, allowed now or not.
    fn all(&self) -> wordperch_accounts::Result<Vec<Entry>> {
        let mut entries = self.listed.clone();
        if self.lists_openrouter {
            return Ok(entries);
        }
        let choice = self.wiring.store.read(settings::reader_open_code)?;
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

    /// The entries readers may use now, in order.
    pub fn entries(&self) -> wordperch_accounts::Result<Vec<Entry>> {
        let all = self.all()?;
        self.wiring.store.read(|db| {
            let mut kept = Vec::new();
            for entry in all {
                if allowed(db, entry.id)? {
                    kept.push(entry);
                }
            }
            Ok(kept)
        })
    }

    /// The routes readers' tasks may run on now (`AccountRoutes.routes`), in order: each allowed entry with the model
    /// it runs. Readers' OpenCode runs the operator's free model, or the owner's as Admin last set it.
    pub fn routes(&self) -> wordperch_accounts::Result<Vec<Arc<AccountRoute>>> {
        let mut routes = Vec::new();
        for entry in self.entries()? {
            let route = match entry.id {
                "claude" => routes::claude(entry),
                "codex" => match &self.voice {
                    Some(provider) => routes::codex(entry, provider),
                    None => continue,
                },
                "openrouter" => {
                    let model = match &self.named {
                        Some(model) => model.clone(),
                        None => self.wiring.store.read(settings::reader_open_code)?.free_model,
                    };
                    routes::open_router(entry, model)
                }
                _ => continue,
            };
            routes.push(Arc::new(route));
        }
        Ok(routes)
    }

    /// One provider readers may use now, or `ai_provider_not_found`.
    pub fn get(&self, id: &str) -> wordperch_accounts::Result<Entry> {
        self.entries()?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or(wordperch_accounts::Error::Failure("ai_provider_not_found"))
    }
}

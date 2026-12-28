use wordperch_intelligence::Intelligence;
use wordperch_providers::accounts::{Accounts, Entry, Wiring};
use wordperch_providers::keys;
use wordperch_providers::settings::Settings;
use wordperch_store::{Error, Store};

use crate::support::store::store;
use crate::*;

const READING_TASKS: [&str; 6] = ["ask", "explain", "quiz", "recap", "word", "xray"];
const PROGRAMS: &str = "claude,codex";

type Set = &'static [(&'static str, &'static str)];

struct Household {
    store: Arc<Store>,
    _dir: tempfile::TempDir,
}

#[derive(Debug, PartialEq, Eq)]
struct SignIn {
    id: String,
    label: String,
    domain: String,
    method: &'static str,
    payer: String,
    harness: Option<String>,
    tasks: Vec<String>,
    closed_to: Vec<&'static str>,
}

fn sign_in(entry: &Entry) -> SignIn {
    let declared = entry.connections.declaration();
    let mut tasks = declared.task_names();
    tasks.sort();
    SignIn {
        id: entry.id.to_string(),
        label: entry.label.to_string(),
        domain: entry.domain.to_string(),
        method: entry.method,
        payer: declared.payer.to_string(),
        harness: entry.harness.as_ref().map(ToString::to_string),
        tasks,
        closed_to: ["ann", "bob"]
            .into_iter()
            .filter(|reader| (entry.not_for)(reader).is_some())
            .collect(),
    }
}

fn ids(offered: &[SignIn]) -> Vec<&str> {
    offered.iter().map(|one| one.id.as_str()).collect()
}

impl Household {
    fn new() -> Self {
        let (dir, store) = store();
        Self { store, _dir: dir }
    }

    fn set(&self, name: &str, value: &str) {
        self.store
            .write(|tx| {
                tx.execute(
                    "INSERT OR REPLACE INTO server_setting(name,value) VALUES(?,?)",
                    [name, value],
                )
                .map_err(Error::from)
            })
            .unwrap();
    }

    fn opens_its_programs(&self) {
        self.set("ai.claude_readers", "true");
        self.set("ai.codex_operator", "ann");
    }

    fn accounts(&self, environment: Set) -> Accounts {
        self.accounts_with(environment, Hosting::unavailable())
    }

    fn accounts_with(&self, environment: Set, hosting: Hosting) -> Accounts {
        let wiring = Wiring {
            store: Arc::clone(&self.store),
            aead: Arc::new(|| None),
            hosting,
            openrouter_api: String::new(),
            codex_revoke: String::new(),
            relay: Arc::new(|| Box::pin(async { Err(wordperch_agents::Error::refused("no relay")) })),
            keys: keys::Keys::of::<wordperch_accounts::Accounts>(),
            settings: Settings::of::<Intelligence>(),
            may_use_ai: Arc::new(|_| true),
            begun: wordperch_providers::readers::Begun::default(),
        };
        let env = |name: &str| {
            let found = environment.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| (*value).to_owned())
        };
        Accounts::new(&env, wiring)
    }

    fn offers(&self, environment: Set) -> Vec<SignIn> {
        let entries = self.accounts(environment).entries().unwrap();
        entries.iter().map(sign_in).collect()
    }
}

const ONLY_PROGRAMS: Set = &[("WORDPERCH_AI_PROVIDERS", PROGRAMS)];
const ROUTER_NAMED_FIRST: Set = &[
    ("WORDPERCH_AI_PROVIDERS", "openrouter,claude,codex"),
    ("WORDPERCH_OPENROUTER_MODEL", MODEL),
    ("WORDPERCH_OPENROUTER_ENDPOINT", "synthetic"),
    ("WORDPERCH_OPENROUTER_CEILING_USD", "0.01"),
];

#[test]
fn turning_opencode_on_hides_and_changes_no_other_sign_in() {
    let home = Household::new();
    home.opens_its_programs();
    let without = home.offers(ONLY_PROGRAMS);
    assert_eq!(ids(&without), ["claude", "codex"]);
    assert_eq!(without[0].closed_to, [""; 0]);
    assert_eq!(without[1].closed_to, ["bob"], "only the one whose plan it is");
    assert!(without.iter().all(|one| one.harness.is_none()), "{without:?}");

    home.set("ai.reader_opencode", "true");
    let mut with = home.offers(ONLY_PROGRAMS);
    assert_eq!(ids(&with), ["claude", "codex", "openrouter"]);
    with.retain(|one| one.id != "openrouter");
    assert_eq!(with, without);

    let mut named = home.offers(ROUTER_NAMED_FIRST);
    assert_eq!(ids(&named), ["openrouter", "claude", "codex"]);
    named.retain(|one| one.id != "openrouter");
    assert_eq!(named, without);

    let routes = home.accounts(ONLY_PROGRAMS).routes().unwrap();
    let choices: Vec<String> = routes.iter().map(|route| route.choice_id()).collect();
    assert_eq!(choices, ["account:claude", "account:codex", "account:openrouter"]);
}

#[test]
fn an_account_already_in_use_notices_that_the_owner_turned_it_off() {
    let home = Household::new();
    home.opens_its_programs();
    home.set("ai.reader_opencode", "true");
    let accounts = home.accounts(ONLY_PROGRAMS);
    let held = |id: &str| accounts.get(id).unwrap().connections;
    for (id, switch, off, on) in [
        ("claude", "ai.claude_readers", "false", "true"),
        ("codex", "ai.codex_operator", "bob", "ann"),
        ("openrouter", "ai.reader_opencode", "false", "true"),
    ] {
        let in_use = held(id);
        assert!(in_use.offered("ann"), "{id}");
        home.set(switch, off);
        assert!(!in_use.offered("ann"), "{id}");
        home.set(switch, on);
        assert!(in_use.offered("ann"), "{id}");
    }
    let named = home.accounts(ROUTER_NAMED_FIRST).get("openrouter").unwrap().connections;
    home.set("ai.reader_opencode", "false");
    assert!(named.offered("ann"), "the server's own settings file names this one");
}

#[derive(Debug)]
struct Plugins(Mutex<Vec<String>>);

impl wordperch_harness_api::Harnesses for Plugins {
    fn find<'a>(&'a self, program: &'a str) -> wordperch_harness_api::Pending<'a, Arc<wordperch_harness_api::Loaded>> {
        unreachable!("nothing starts {program} here")
    }

    fn connected(&self) -> Option<Vec<String>> {
        Some(self.0.lock().unwrap().clone())
    }
}

#[test]
fn an_account_already_in_use_notices_that_its_plugin_was_turned_off() {
    let home = Household::new();
    home.opens_its_programs();
    home.set("ai.reader_opencode", "true");
    let every = ["claude", "codex", "opencode"].map(str::to_owned);
    let plugins = Arc::new(Plugins(Mutex::new(every.to_vec())));
    let hosting = Hosting {
        harnesses: Arc::<Plugins>::clone(&plugins),
        ..Hosting::unavailable()
    };
    let accounts = home.accounts_with(ONLY_PROGRAMS, hosting);
    for (id, program) in [("claude", "claude"), ("codex", "codex"), ("openrouter", "opencode")] {
        let in_use = accounts.get(id).unwrap().connections;
        assert!(in_use.offered("ann"), "{id}");
        plugins.0.lock().unwrap().retain(|on| on != program);
        assert!(!in_use.offered("ann"), "{id}");
        plugins.0.lock().unwrap().push(program.to_owned());
        assert!(in_use.offered("ann"), "{id}");
    }
}

#[test]
fn opencode_opens_no_sign_in_the_owner_keeps_closed() {
    let home = Household::new();
    home.set("ai.reader_opencode", "true");
    assert_eq!(ids(&home.offers(ONLY_PROGRAMS)), ["openrouter"]);
    home.opens_its_programs();
    home.set("ai.reader_opencode", "false");
    assert_eq!(ids(&home.offers(ONLY_PROGRAMS)), ["claude", "codex"]);
}

#[test]
fn opencode_runs_a_readers_openrouter_key_for_the_reading_tasks_and_nothing_else() {
    const EVERYTHING: Set = &[(
        "WORDPERCH_AI_PROVIDERS",
        "claude,codex,openai,anthropic,google,antigravity,copilot,opencode,ollama",
    )];
    let home = Household::new();
    home.opens_its_programs();
    home.set("ai.reader_opencode", "true");
    let offered = home.offers(EVERYTHING);
    assert_eq!(ids(&offered), ["claude", "codex", "openrouter"]);
    let through: Vec<&SignIn> = offered.iter().filter(|one| one.harness.is_some()).collect();
    assert_eq!(
        through,
        [&SignIn {
            id: "openrouter".to_owned(),
            label: "OpenRouter".to_owned(),
            domain: "openrouter.ai".to_owned(),
            method: "api_key",
            payer: "personal-credits".to_owned(),
            harness: Some("opencode".to_owned()),
            tasks: READING_TASKS.map(str::to_owned).to_vec(),
            closed_to: Vec::new(),
        }]
    );
}

#[tokio::test]
async fn another_providers_key_is_not_taken_for_an_openrouter_key() {
    let home = Household::new();
    home.set("ai.reader_opencode", "true");
    let openrouter = home.accounts(ONLY_PROGRAMS).get("openrouter").unwrap();
    let sign_in = openrouter.connections.provider().begin_sign_in("ann").await.unwrap();
    for start in ["sk-ant-api03", "sk-proj", "sk", "gho"] {
        let refused = sign_in.prepare(&format!("{start}-{}", "5e".repeat(32))).unwrap_err();
        assert_eq!(refused.problem, Problem::SignInCodeFormat, "{start}");
    }
    assert_eq!(sign_in.prepare(&router::good()).unwrap(), router::good());
}

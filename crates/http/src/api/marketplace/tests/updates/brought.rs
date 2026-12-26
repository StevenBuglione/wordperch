mod kept;

use std::sync::atomic::{AtomicBool, Ordering};

use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::host::Env;
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::recipes::document::Addresses;
use wordperch_agents::service::Engines;
use wordperch_contract::types::{AgentDownloadApproval, PluginChangeHow};
use wordperch_harness_api::{Harnesses, Loaded, Pending, Supplied};
use wordperch_plugins::harness::Installed;
use wordperch_plugins::host::Host;
use wordperch_testkit::engine::{ANY_IMAGE, Program};

use super::*;
use crate::Services as _;

const ANTIGRAVITY: &str = "wordperch-antigravity";
const PATH: &str = "admin/plugin-updates/plugin/wordperch-antigravity";
const TERMS: &str = "https://antigravity.google/terms/";
const OLDER: &str = "1.0.0";
const OLDER_PROGRAM: &str = "1.5.28";
const VERSION: &str = "1.5.29";
const TAKES: Duration = Duration::from_secs(1);

#[derive(Debug)]
struct FromTheTestVendor {
    installed: Installed,
    address: String,
}

fn file_of(version: &str) -> String {
    format!("synthetic agent {version}")
}

impl Harnesses for FromTheTestVendor {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        self.installed.find(program)
    }

    fn supplied(&self) -> Vec<Arc<Supplied>> {
        let moved = |supplied: Arc<Supplied>| {
            let mut supplied = Supplied::clone(&supplied);
            let version = supplied.supply.version.clone();
            supplied.supply.archive_member = None;
            for download in supplied.supply.downloads.values_mut() {
                download.source = format!("http://{}/vendor/agent-{version}", self.address);
                download.sha256 = sha256(file_of(&version).as_bytes());
                download.sha512.clear();
                download.libraries.clear();
            }
            Arc::new(supplied)
        };
        self.installed.supplied().into_iter().map(moved).collect()
    }
}

struct Agent {
    broken: AtomicBool,
}

impl Program for Agent {
    fn start(&self, _spec: &Value) -> Option<Transcript> {
        let broken = self.broken.load(Ordering::Relaxed);
        let printed = if broken {
            "it broke".to_owned()
        } else {
            format!("{OLDER_PROGRAM} {VERSION}")
        };
        Some(Transcript::new(0).stdout(&format!("{printed}\n")))
    }
}

struct Brought {
    world: World,
    plugins: Host,
    agent: Arc<Agent>,
    program: String,
}

fn package(change: impl Fn(&mut Value)) -> Arc<[u8]> {
    let bytes = std::fs::read(shelf().join("wordperch-antigravity.wasm")).unwrap();
    let manifest = include_str!("../../../../../../../plugins/contract-fixtures/wordperch-antigravity.json");
    let mut manifest: Value = serde_json::from_str(manifest).unwrap();
    manifest["version"] = json!(OLDER);
    change(&mut manifest);
    wordperch_plugins::package::with_manifest(&bytes, &manifest.to_string()).into()
}

fn newest() -> Value {
    let manifest = include_str!("../../../../../../../plugins/contract-fixtures/wordperch-antigravity.json");
    serde_json::from_str::<Value>(manifest).unwrap()["version"].clone()
}

async fn agents(home: &Home, vendor: &Vendor, engine: &FakeEngine, plugins: Host) -> Arc<AgentHost> {
    let state = home.state.path();
    let trust_store = state.join("trust.crt");
    std::fs::write(&trust_store, b"synthetic trust store").unwrap();
    let env: Env = Arc::new(move |name: &str| {
        let folder = trust_store.parent().unwrap().join("helpers");
        match name {
            "WORDPERCH_AGENT_TRUST_STORE" => Some(trust_store.display().to_string()),
            "WORDPERCH_AGENT_HELPERS" => Some(folder.display().to_string()),
            _ => None,
        }
    });
    let harnesses: Arc<dyn Harnesses> = Arc::new(FromTheTestVendor {
        installed: Installed::new(Some(plugins)),
        address: vendor.registry.host().clone(),
    });
    let listed = Arc::clone(&harnesses);
    let supplying = move || {
        let recipe = |one: &Arc<Supplied>| {
            let recipe = wordperch_providers::plugged::recipe(one, Addresses::LoopbackForTests);
            Arc::new(recipe.unwrap())
        };
        listed.supplied().iter().map(recipe).collect()
    };
    let trust = Trust::allowing(Arc::new(|| true)).supplying(Arc::new(supplying));
    let recipes = Recipes::open(state, trust).allowing_loopback_for_tests();
    let engines = Engines::at(vec![EngineSocket::private(engine.socket())]);
    let plans = crate::Tested::agent_plans(harnesses);
    Arc::new(AgentHost::on(engines, env, state, plans, recipes).await.unwrap())
}

impl Brought {
    async fn by(older: Arc<[u8]>) -> Self {
        Box::pin(Self::by_a_server_with(older, None)).await
    }

    async fn by_a_server_with(older: Arc<[u8]>, terminal: Option<&[u8]>) -> Self {
        let (home, vendor) = (Home::new(), Vendor::start());
        if let Some(terminal) = terminal {
            put_terminal(&home, terminal);
        }
        for version in [OLDER_PROGRAM, VERSION] {
            let path = format!("/vendor/agent-{version}");
            vendor.registry.set_file(&path, file_of(version).as_bytes());
        }
        let engine = FakeEngine::start(home.state.path()).unwrap();
        let agent = Arc::new(Agent {
            broken: AtomicBool::new(false),
        });
        let program: Arc<dyn Program> = Arc::<Agent>::clone(&agent);
        engine.program(ANY_IMAGE, program);
        let server = home.offering(Some(shelf()), None, &[ANTIGRAVITY]);
        let plugins = server.plugin_host().await.unwrap();
        plugins.replace(older, &[], true, PluginChangeHow::Owner).await.unwrap();
        let host = agents(&home, &vendor, &engine, plugins.clone()).await;
        server.agent_host.hold(Arc::clone(&host));
        let program = plugins.supplied_programs()[0].id.clone();
        let brought = Self {
            world: World {
                home,
                server,
                vendor,
                engine,
                host,
            },
            plugins,
            agent,
            program,
        };
        let terms = brought.world.host.recipes.program(&brought.program).unwrap().terms;
        let approval = AgentDownloadApproval {
            approved: true,
            terms: terms.to_string(),
        };
        let host = &brought.world.host;
        host.approve_download(&brought.program, &approval).await.unwrap();
        brought.once_it_answers().await;
        brought
    }

    async fn answers(&self) -> bool {
        self.world.host.images.verified(&self.program).await.is_ok()
    }

    async fn once_it_answers(&self) {
        for _ in 0..500 {
            if self.answers().await {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.world.host.images.last());
    }

    async fn row(&self) -> Value {
        let updates = self.world.updates().await;
        let rows = updates["available"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{updates}");
        rows[0].clone()
    }

    async fn press(&self) -> Value {
        let row = self.row().await;
        let body = json!({"version": row["to"], "permissions": row["permissions"], "allow": true});
        self.world.ok("POST", &format!("{PATH}/update"), body).await
    }

    async fn settled(&self) -> Value {
        let running = |row: &Value| row["progress"].is_object() && row["progress"]["problem"].is_null();
        self.world
            .once_updated(|updates| !updates["available"].as_array().unwrap().iter().any(running))
            .await
    }

    async fn page(&self) -> Value {
        self.world.item(ANTIGRAVITY).await
    }

    fn downloads(&self) -> usize {
        let asked = self.world.vendor.registry.requests();
        asked.iter().filter(|line| line.contains("/vendor/agent-")).count()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_plugin_with_the_same_program_still_answers_when_its_update_is_done() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    let downloads = brought.downloads();
    brought.world.engine.slow_to_create(TAKES);
    let answer = brought.press().await;
    assert!(answer["available"][0]["progress"].is_object(), "{answer}");
    let done = brought.settled().await;
    assert!(brought.answers().await, "{done}");
    assert_eq!(brought.page().await["installed"], newest());
    assert_eq!(state(&brought.page().await), "INSTALLED");
    assert_eq!(brought.downloads(), downloads, "the saved download is used again");
    assert!(none_available(&done), "{done}");
    let recent = done["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 1, "{done}");
    assert_eq!(recent[0]["to"], newest(), "the program itself didn't change: {done}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn going_back_to_the_plugin_before_keeps_the_program_answering() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    brought.press().await;
    brought.settled().await;
    let downloads = brought.downloads();
    brought.world.engine.slow_to_create(TAKES);
    let back = brought.world.ok("POST", &format!("{PATH}/back"), Value::Null).await;
    assert_eq!(back["recent"][0]["how"], "WENT_BACK", "{back}");
    assert!(
        back["available"][0]["progress"].is_object(),
        "the page waits for it: {back}"
    );
    let settled = brought.settled().await;
    assert!(brought.answers().await, "{settled}");
    assert_eq!(brought.page().await["installed"], OLDER);
    assert_eq!(brought.downloads(), downloads);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_that_updates_itself_at_night_leaves_its_program_answering() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    brought.world.turn_on().await;
    assert!(brought.world.sleep_through(night(1)).await);
    assert_eq!(brought.page().await["installed"], newest());
    assert!(brought.answers().await);
    assert_eq!(brought.world.updates().await["recent"][0]["how"], "AUTOMATIC");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_that_cant_be_prepared_again_brings_the_old_plugin_back() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    brought.agent.broken.store(true, Ordering::Relaxed);
    brought.press().await;
    let failed = brought.settled().await;
    let problem = &failed["available"][0]["progress"]["problem"];
    let said = "The program didn't pass WordPerch's check, so it wasn't turned on. The version you have still works.";
    assert_eq!(problem, said, "{failed}");
    assert_eq!(brought.page().await["installed"], OLDER);
    assert!(brought.answers().await, "the version before still answers");

    brought.world.turn_on().await;
    assert!(brought.world.sleep_through(night(1)).await);
    assert_eq!(brought.page().await["installed"], OLDER);
    assert!(brought.answers().await, "a night that fails changes nothing either");

    brought.agent.broken.store(false, Ordering::Relaxed);
    brought.press().await;
    brought.settled().await;
    assert_eq!(brought.page().await["installed"], newest());
    assert!(brought.answers().await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_with_a_newer_program_downloads_it_once_and_goes_back_without_a_download() {
    let older = package(|manifest| manifest["harness"]["supply"]["version"] = json!(OLDER_PROGRAM));
    let brought = Box::pin(Brought::by(older)).await;
    let downloads = brought.downloads();
    brought.press().await;
    let done = brought.settled().await;
    assert!(brought.answers().await, "{done}");
    assert_eq!(brought.page().await["program"]["installed"], VERSION);
    assert_eq!(brought.downloads(), downloads + 1);
    let recent = done["recent"].as_array().unwrap();
    assert_eq!((recent.len(), &recent[0]["canGoBack"]), (1, &json!(true)), "{done}");

    brought.world.ok("POST", &format!("{PATH}/back"), Value::Null).await;
    brought.settled().await;
    assert!(brought.answers().await);
    let page = brought.page().await;
    assert_eq!(
        (&page["installed"], &page["program"]["installed"]),
        (&json!(OLDER), &json!(OLDER_PROGRAM))
    );
    assert_eq!(brought.downloads(), downloads + 1, "the image before was kept");
}

fn under_older_terms() -> Arc<[u8]> {
    package(|manifest| manifest["harness"]["supply"]["terms"] = json!("https://antigravity.google/older-terms/"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn new_terms_are_read_before_the_update_and_the_program_answers_all_along() {
    let brought = Box::pin(Brought::by(under_older_terms())).await;
    let row = brought.row().await;
    assert_eq!((&row["kind"], &row["terms"]), (&json!("PLUGIN"), &json!(TERMS)));
    assert_eq!(row["asks"], json!([format!("Accept Google's terms: {TERMS}")]));
    let all = brought.world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!([]));
    let path = format!("{PATH}/update");
    let plain = json!({"version": row["to"], "permissions": [], "allow": true});
    let (status, answer) = brought.world.send("POST", &path, plain).await;
    assert_eq!((status, &answer["code"]), (409, &json!("update_needs_approval")));
    assert_eq!(brought.page().await["installed"], OLDER);
    assert!(brought.answers().await);

    let read = json!({"version": row["to"], "permissions": [], "terms": TERMS, "allow": true});
    brought.world.ok("POST", &path, read).await;
    let done = brought.settled().await;
    assert!(brought.answers().await, "{done}");
    assert!(none_available(&done), "{done}");
    assert_eq!(brought.page().await["installed"], newest());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_that_fails_under_new_terms_leaves_the_old_plugin_answering() {
    let brought = Box::pin(Brought::by(under_older_terms())).await;
    brought.agent.broken.store(true, Ordering::Relaxed);
    let read = json!({"version": newest(), "permissions": [], "terms": TERMS, "allow": true});
    brought.world.ok("POST", &format!("{PATH}/update"), read).await;
    let failed = brought.settled().await;
    let row = &failed["available"][0];
    assert!(row["progress"]["problem"].is_string(), "{failed}");
    assert_eq!(row["terms"], TERMS, "the terms are shown again: {failed}");
    assert_eq!(brought.page().await["installed"], OLDER);
    assert!(brought.answers().await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_night_never_leaves_a_program_waiting_for_terms() {
    let brought = Box::pin(Brought::by(under_older_terms())).await;
    brought.world.turn_on().await;
    assert!(brought.world.sleep_through(night(1)).await);
    assert_eq!(brought.page().await["installed"], OLDER);
    assert!(brought.answers().await);
    assert_eq!(brought.row().await["to"], newest(), "the owner can still choose it");
}

fn by_hand() -> Arc<[u8]> {
    package(|manifest| manifest["version"] = json!("9.0.0"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_installed_from_a_file_gets_its_program_prepared_without_an_update() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    let downloads = brought.downloads();
    crate::api::marketplace::mending::spawn(&brought.world.server);
    brought.plugins.set_developer(true).await.unwrap();
    brought.plugins.install(by_hand()).await.unwrap();
    brought.plugins.approve(ANTIGRAVITY, &[]).await.unwrap();
    brought.once_it_answers().await;
    assert_eq!(brought.page().await["installed"], "9.0.0");
    assert_eq!(brought.downloads(), downloads);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_left_behind_is_offered_again_and_repaired_by_a_restart() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    let owner = PluginChangeHow::Owner;
    brought.plugins.replace(by_hand(), &[], true, owner).await.unwrap();
    assert!(!brought.answers().await);
    let page = brought.page().await;
    assert_eq!(state(&page), "STOPPED", "{page}");
    let problem = "Its program has to be prepared again before it can answer.";
    assert_eq!(page["progress"]["problem"], problem);
    let updates = brought.world.updates().await;
    assert!(none_available(&updates), "there is nothing newer to offer: {updates}");

    let World {
        home, vendor, engine, ..
    } = &brought.world;
    let restarted = agents(home, vendor, engine, brought.plugins.clone()).await;
    for _ in 0..500 {
        if restarted.images.verified(&brought.program).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    restarted.images.verified(&brought.program).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn trying_again_on_the_plugins_own_page_prepares_the_program() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    let owner = PluginChangeHow::Owner;
    brought.plugins.replace(by_hand(), &[], true, owner).await.unwrap();
    brought.world.engine.slow_to_create(TAKES);
    assert_eq!(state(&brought.world.get(ANTIGRAVITY).await), "INSTALLING");
    let page = brought
        .world
        .until(ANTIGRAVITY, |item| state(item) != "INSTALLING")
        .await;
    assert_eq!(state(&page), "INSTALLED", "{page}");
    assert!(brought.answers().await);
}

fn put_terminal(home: &Home, bytes: &[u8]) {
    let folder = home.state.path().join("helpers");
    std::fs::create_dir_all(&folder).unwrap();
    for architecture in ["amd64", "arm64"] {
        std::fs::write(folder.join(format!("terminal-linux-{architecture}")), bytes).unwrap();
    }
}

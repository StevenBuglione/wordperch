#![expect(clippy::unwrap_used, clippy::panic, reason = "tests fail by panicking")]

#[path = "harness_plugin/antigravity.rs"]
mod antigravity;
#[path = "harness_plugin/antigravity_again.rs"]
mod antigravity_again;
#[path = "harness_plugin/antigravity_history.rs"]
mod antigravity_history;
#[path = "harness_plugin/antigravity_question.rs"]
mod antigravity_question;
#[path = "harness_plugin/antigravity_voice.rs"]
mod antigravity_voice;
#[path = "../../plugins/tests/common/mod.rs"]
mod common;
#[expect(dead_code, reason = "the tests use the program's answers, not its main function")]
#[path = "../../../plugins/samples/hello-agent/examples/hello-agent.rs"]
mod hello_agent;
#[path = "harness_plugin/real_containers.rs"]
mod real_containers;
#[path = "../../../plugins/contract-fixtures/antigravity.rs"]
mod stand_in;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use common::Lab;
use serde_json::{Value, json};
use wordperch_agents::discovery::EngineSocket;
use wordperch_agents::host::{Env, VENDOR_WAITING};
use wordperch_agents::images::{ImageFacts, ImageUpdate, MemoryLedger, ProgramSource, RecipeImages};
use wordperch_agents::recipes::book::{Recipes, Trust};
use wordperch_agents::recipes::document::Addresses;
use wordperch_agents::runs::AgentRuns;
use wordperch_agents::runtime::{AgentRuntime, Installation};
use wordperch_agents::service::Engines;
use wordperch_agents::sha256;
use wordperch_agents::updates::HarnessPlan;
use wordperch_core::language::Language;
use wordperch_harness_api::{Harnesses, Loaded, Pending, Supplied};
use wordperch_plugins::harness::Installed;
use wordperch_providers::hosting::Hosting;
use wordperch_providers::plugged::{self, PluggedProvider, Times};
use wordperch_providers::{AccountProvider as _, AccountStatus, Disconnection, Draft, Problem, TaskRequest};
use wordperch_providers_api::turns::Turns;
use wordperch_testkit::engine::{FakeEngine, Program, Reaction, Transcript};
use wordperch_testkit::registry::Registry;

const HELLO: &str = "hello-agent";
const VENDORS_FILE: &[u8] = b"synthetic static program";
const PASSAGE: &str = "Mara left the key beside the river.";

struct HelloAgent;

fn command(spec: &Value) -> Vec<String> {
    let words = spec["Cmd"].as_array().into_iter().flatten();
    words.filter_map(Value::as_str).map(str::to_owned).collect()
}

impl Program for HelloAgent {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        Some(match hello_agent::printed(&command(spec)) {
            Some(version) => Transcript::new(0).stdout(&format!("{version}\n")),
            None => Transcript::new(0).input().held(),
        })
    }

    fn read(&self, _spec: &Value, line: &[u8]) -> Reaction {
        let answers = hello_agent::answered(&String::from_utf8_lossy(line));
        let lines = answers.iter().map(|line| format!("{line}\n"));
        lines.fold(Reaction::default(), |all, line| all.stdout(&line))
    }
}

#[derive(Debug)]
struct FromTheTestVendor {
    installed: Installed,
    source: String,
    sha256: String,
}

impl Harnesses for FromTheTestVendor {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        self.installed.find(program)
    }

    fn supplied(&self) -> Vec<Arc<Supplied>> {
        let moved = |supplied: Arc<Supplied>| {
            let mut supplied = Supplied::clone(&supplied);
            supplied.supply.archive_member = None;
            for download in supplied.supply.downloads.values_mut() {
                download.source.clone_from(&self.source);
                download.sha256.clone_from(&self.sha256);
                download.sha512.clear();
                download.libraries.clear();
            }
            Arc::new(supplied)
        };
        self.installed.supplied().into_iter().map(moved).collect()
    }
}

struct World {
    lab: Lab,
    engine: FakeEngine,
    vendor: Registry,
    runtime: AgentRuntime,
    harnesses: Arc<dyn Harnesses>,
    recipes: Recipes,
    images: RecipeImages,
    trust_store: String,
    program: Arc<dyn Program>,
}

fn package(path: &str) -> Arc<[u8]> {
    let plugins = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/");
    std::fs::read(format!("{plugins}{path}")).unwrap().into()
}

async fn installed(program_sha256: &str) -> World {
    let lab = Lab::new(|_| {});
    let hello = package("samples/hello-agent/hello-agent.wasm");
    let info = lab.host.install(hello).await.unwrap();
    assert_ne!(info.reviewed, Some(true));
    let shown = info.runs.unwrap();
    assert_eq!(
        shown.notice.unwrap(),
        "WordPerch hasn't reviewed this program. You're responsible for following Example's terms."
    );
    assert_eq!(shown.hosts, ["api.example.com"]);
    let host = Installed::new(Some(lab.host.clone()));
    assert_eq!(host.supplied(), [], "nothing runs before the owner approves the plugin");
    lab.host.approve(HELLO, &[]).await.unwrap();
    world(lab, program_sha256, Arc::new(HelloAgent)).await
}

async fn world(lab: Lab, program_sha256: &str, program: Arc<dyn Program>) -> World {
    let host = Installed::new(Some(lab.host.clone()));
    let vendor = Registry::start(Vec::new()).unwrap();
    vendor.set_file("/vendor/hello-agent", VENDORS_FILE);
    let harnesses: Arc<dyn Harnesses> = Arc::new(FromTheTestVendor {
        installed: host,
        source: format!("http://{}/vendor/hello-agent", vendor.host()),
        sha256: program_sha256.to_owned(),
    });
    let listed = Arc::clone(&harnesses);
    let supplying = move || {
        let supplied = listed.supplied();
        let recipes = supplied
            .iter()
            .map(|one| plugged::recipe(one, Addresses::LoopbackForTests));
        recipes.map(|recipe| Arc::new(recipe.unwrap())).collect()
    };
    let trust = Trust::allowing(Arc::new(|| true)).supplying(Arc::new(supplying));
    let recipes = Recipes::open(lab.dir.path(), trust).allowing_loopback_for_tests();
    let engine = FakeEngine::start(lab.dir.path()).unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    let runtime = AgentRuntime::new(status, &[7u8; 32], &Installation::named("test").unwrap()).unwrap();
    let images = RecipeImages::new(runtime.clone(), Arc::new(MemoryLedger::default()), BTreeSet::new())
        .trusting(Arc::new(|_| true));
    let trust_store = lab.dir.path().join("trust.crt");
    std::fs::write(&trust_store, b"synthetic trust store").unwrap();
    World {
        trust_store: trust_store.display().to_string(),
        lab,
        engine,
        vendor,
        runtime,
        harnesses,
        recipes,
        images,
        program,
    }
}

impl World {
    fn supplied(&self) -> Arc<Supplied> {
        self.harnesses.supplied().pop().unwrap()
    }

    fn plan(&self) -> HarnessPlan {
        let trust = self.trust_store.clone();
        let helpers = self.lab.dir.path().join("helpers").display().to_string();
        let env: Env = Arc::new(move |name: &str| match name {
            "WORDPERCH_AGENT_TRUST_STORE" => Some(trust.clone()),
            "WORDPERCH_AGENT_HELPERS" => Some(helpers.clone()),
            _ => None,
        });
        plugged::plan(&self.runtime, &env, &self.recipes, &self.supplied()).unwrap()
    }

    fn accept_the_terms(&self) {
        let supplied = self.supplied();
        let terms = supplied.supply.terms.as_str();
        self.recipes.approve(&supplied.id, terms, SystemTime::now()).unwrap();
    }

    async fn update(&self) -> ImageUpdate {
        let plan = self.plan();
        let image = format!("sha256:{}", sha256(plan.recipe.tag().as_bytes()));
        self.engine.program(&image, Arc::clone(&self.program));
        self.images
            .update(&plan.recipe, &plan.source, &plan.layout, &plan.smoke)
            .await
    }

    async fn built(&self) -> PluggedProvider {
        let hosting = self.hosting(wordperch_testkit::turns::OneTurn::shared()).await;
        PluggedProvider::new(hosting, self.supplied(), Times::default())
    }

    async fn hosting(&self, turns: Arc<dyn Turns>) -> Hosting {
        self.accept_the_terms();
        let (ImageUpdate::Updated { image, .. } | ImageUpdate::Unchanged { image }) = self.update().await else {
            panic!("the image was not built");
        };
        let recipe = self.plan().recipe;
        let facts = ImageFacts {
            image,
            program: recipe.program,
            version: recipe.version,
            revision: recipe.revision,
            sha256: recipe.sha256,
            signed: None,
        };
        Hosting {
            desk: wordperch_providers::desk::Desk::at(wordperch_testkit::turns::ADDRESS, turns),
            runtime: Some(self.runtime.clone()),
            verified: Arc::new(move |_| {
                let facts = facts.clone();
                Box::pin(async move { Ok(facts) })
            }),
            proxy: Arc::new(|_| Box::pin(async { Ok("http://10.89.0.2:3128".to_owned()) })),
            prepare: Arc::new(|| Box::pin(async { Ok(format!("sha256:{}", sha256(b"prepare"))) })),
            runs: Arc::new(AgentRuns::default()),
            harnesses: Arc::clone(&self.harnesses),
        }
    }

    fn agents(&self) -> Vec<Value> {
        let created = self.engine.created().into_iter();
        created.filter(|spec| command(spec) == ["answer"]).collect()
    }
}

fn question() -> TaskRequest {
    let mut request = TaskRequest::new("ann", "ask", vec![PASSAGE.into()]);
    request.question = Some("Where is the key?".into());
    request.prose = true;
    request
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_from_a_plugin_answers_after_the_owner_accepts_its_terms() {
    let world = installed(&sha256(VENDORS_FILE)).await;
    let waiting = world.plan();
    assert!(matches!(waiting.source, ProgramSource::Refused(ref why) if why == VENDOR_WAITING));
    assert_eq!(world.vendor.requests(), Vec::<String>::new());

    let provider = world.built().await;
    let declared = provider.declaration();
    assert_eq!(
        (&*declared.label, &*declared.id),
        ("Hello Agent", &*world.supplied().id)
    );
    assert!(
        declared
            .data_handling
            .pick(Language::English)
            .ends_with("WordPerch hasn't reviewed this program.")
    );
    assert_eq!(provider.status("ann").await.unwrap(), AccountStatus::SignedOut);
    assert_eq!(provider.run(question()).await.unwrap_err().problem, Problem::SignedOut);

    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    assert_eq!((sign_in.finished(), sign_in.user_code()), (Some(true), None));
    assert_eq!(provider.status("ann").await.unwrap(), AccountStatus::Connected);
    assert_eq!(provider.status("bob").await.unwrap(), AccountStatus::SignedOut);

    let heard = Arc::new(Mutex::new(Vec::new()));
    let pieces = Arc::clone(&heard);
    let mut request = question();
    request.on_text = Arc::new(move |text: &str| pieces.lock().unwrap().push(text.to_owned()));
    let thought = Arc::new(Mutex::new(Vec::new()));
    let thoughts = Arc::clone(&thought);
    request.on_reasoning = Arc::new(move |text: &str, summary: bool| {
        thoughts.lock().unwrap().push((text.to_owned(), summary));
    });
    let answer = provider.run(request).await.unwrap();
    let Draft::Prose { text, .. } = answer.draft else {
        panic!("{:?}", answer.draft);
    };
    assert_eq!(text, format!("The passage says: {PASSAGE}"));
    assert_eq!(*heard.lock().unwrap(), ["The passage says: ", PASSAGE]);
    assert_eq!(
        *thought.lock().unwrap(),
        ["I look for ", "the first passage.", "\n\n"].map(|text| (text.to_owned(), false)),
        "this program declares its thinking itself, not a summary"
    );

    assert_eq!(provider.disconnect("ann").await.unwrap(), Disconnection::Removed);
    assert_eq!(provider.status("ann").await.unwrap(), AccountStatus::SignedOut);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_question_says_why_the_programs_image_was_refused() {
    let world = installed(&sha256(VENDORS_FILE)).await;
    let mut hosting = world.hosting(wordperch_testkit::turns::OneTurn::shared()).await;
    let provider = PluggedProvider::new(hosting.clone(), world.supplied(), Times::default());
    provider.begin_sign_in("ann").await.unwrap();
    let untrusted = "The image was built from a recipe this server no longer trusts";
    hosting.verified = Arc::new(move |_| Box::pin(async move { Err(wordperch_agents::Error::refused(untrusted)) }));
    let provider = PluggedProvider::new(hosting, world.supplied(), Times::default());
    let failure = provider.run(question()).await.unwrap_err();
    assert_eq!(failure.problem, Problem::Unavailable);
    let detail = failure.detail.unwrap();
    assert_eq!(wordperch_harness_api::reason(&detail), "image_untrusted", "{detail}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_sandbox_is_the_manifests_whatever_the_translator_wants() {
    let world = installed(&sha256(VENDORS_FILE)).await;
    let provider = world.built().await;
    provider.begin_sign_in("ann").await.unwrap();
    provider.run(question()).await.unwrap();
    let agents = world.agents();
    let [spec] = agents.as_slice() else {
        panic!("{agents:?}")
    };
    assert_eq!(spec["Entrypoint"], json!(["/opt/agent/program"]));
    let host = &spec["HostConfig"];
    assert_eq!(host["Memory"], json!(256 << 20));
    assert_eq!(host["PidsLimit"], json!(16));
    assert_eq!(
        (&host["ReadonlyRootfs"], &host["CapDrop"]),
        (&json!(true), &json!(["ALL"]))
    );
    let network = host["NetworkMode"].as_str().unwrap();
    let inspected = world.engine.requests();
    let created = inspected
        .iter()
        .filter(|request| request.line() == "POST /networks/create");
    let networks: Vec<Value> = created.filter_map(wordperch_testkit::engine::Request::json).collect();
    assert!(
        networks
            .iter()
            .any(|one| one["Name"] == network && one["Internal"] == true),
        "{network}: {networks:?}"
    );

    let declarations = world.recipes.declarations(&|_| None);
    let declared = declarations.iter().find(|one| one.id == *world.supplied().id).unwrap();
    assert_eq!(declared.recipe.as_ref().unwrap().egress, ["api.example.com"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_file_is_never_built_or_started() {
    let wrong = installed(&sha256(b"what the vendor published")).await;
    wrong.accept_the_terms();
    let ImageUpdate::Failed { reasons, kept } = wrong.update().await else {
        panic!("another file was built");
    };
    assert_eq!(kept, None);
    assert!(
        reasons[0].contains("doesn't match the recipe's checksum"),
        "{reasons:?}"
    );

    let world = installed(&sha256(VENDORS_FILE)).await;
    let provider = world.built().await;
    provider.begin_sign_in("ann").await.unwrap();
    let id = world.supplied().id.clone();
    let replaced = json!({"dev.wordperch.agent.program": id, "dev.wordperch.agent.sha256": sha256(b"another program")});
    world.engine.image(&world.plan().recipe.tag(), replaced);
    let refused = provider.run(question()).await.unwrap_err();
    assert_eq!(refused.problem, Problem::Unavailable);
    assert_eq!(world.agents(), Vec::<Value>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turning_off_the_developer_setting_stops_the_program() {
    let world = installed(&sha256(VENDORS_FILE)).await;
    let id = world.supplied().id.clone();
    assert!(world.harnesses.find(&id).await.is_ok());
    wordperch_plugins::reviewed::set_developer(&world.lab.store, false).unwrap();
    assert_eq!(world.harnesses.supplied(), []);
    assert!(world.harnesses.find(&id).await.is_err());
    assert!(world.recipes.program(&id).is_none());
}

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_agents::sha256;
use wordperch_harness_api::Harnesses as _;
use wordperch_intelligence::providers::agreements::{self, Agreements};
use wordperch_intelligence::providers::readers::ReaderProviders;
use wordperch_intelligence::providers::{AccountProvider as _, AccountStatus, Disconnection, Draft, Problem, Surface};
use wordperch_intelligence_api::providers::readers::Agreement;
use wordperch_plugins::harness::Installed;
use wordperch_store::Error;
use wordperch_testkit::engine::{Program, Reaction, Transcript};

use super::common::{ANN, Lab};
use super::stand_in::{ANSWER, Agy, CHOSEN, FIRST, HOLD};
use super::{PASSAGE, PluggedProvider, VENDORS_FILE, World, command, package, question, world};

pub(super) const ID: &str = "wordperch-antigravity";
const CODE: &str = "4/0synthetic-code";
const PAGE: &str = "https://accounts.google.com/o/oauth2/auth?client_id=synthetic";
const SETTINGS: &str = ".gemini/antigravity-cli/settings.json";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum First {
    #[default]
    Asks,
    Settled,
    Changed,
    Unknown,
    SignsIn,
    SignedOut,
    KeepsSigningIn,
}

#[derive(Default)]
pub(super) struct Account {
    pub(super) signed_in: Vec<String>,
    revoked: bool,
    drops: bool,
    tool: Option<String>,
    unasked: bool,
    pub(super) first: First,
    pub(super) refusals: Vec<&'static str>,
    running: BTreeMap<String, Agy>,
}

#[derive(Default)]
pub(super) struct FakeAgy(Mutex<Account>);

fn volume(spec: &Value) -> String {
    spec.pointer("/HostConfig/Mounts")
        .map_or_else(String::new, ToString::to_string)
}

impl FakeAgy {
    pub(super) fn account(&self) -> MutexGuard<'_, Account> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Program for FakeAgy {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        let (words, whose) = (command(spec), volume(spec));
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let mut account = self.account();
        Some(match words.as_slice() {
            ["--version"] => Transcript::new(0).stdout("1.5.29\n"),
            ["login", "--status"] => Transcript::new(i64::from(!account.signed_in.contains(&whose))),
            ["login", "--no-browser"] => Transcript::new(0)
                .stdout(&format!("Open this page to sign in:\n{PAGE}\nPaste the code:\n"))
                .input(),
            ["logout"] => {
                account.signed_in.retain(|one| *one != whose);
                Transcript::new(0)
            }
            ["acp", ..] => {
                let agy = Agy {
                    signed_in: account.signed_in.contains(&whose) && !account.revoked,
                    tool: account.tool.clone(),
                    unasked: account.unasked,
                    ..Agy::default()
                };
                account.running.insert(whose, agy);
                (0..64).fold(Transcript::new(0), |held, _| held.input()).held()
            }
            [description, program, "--sandbox"] => {
                assert_eq!(*program, "/opt/agent/program");
                super::antigravity_voice::started(description, account.first)
            }
            other => panic!("the program was started with {other:?}"),
        })
    }

    fn read(&self, spec: &Value, line: &[u8]) -> Reaction {
        let (words, whose) = (command(spec), volume(spec));
        let line = String::from_utf8_lossy(line);
        let mut account = self.account();
        if words.first().is_some_and(|word| word == "login") {
            if line.trim() != CODE {
                return Reaction::default().exit(1);
            }
            account.signed_in.push(whose);
            return Reaction::default().exit(0);
        }
        if words.last().is_some_and(|word| word == "--sandbox") && words.len() == 3 {
            if line.contains(r#""do":"press""#) && !account.refusals.is_empty() {
                return super::antigravity_voice::refuses(account.refusals.remove(0));
            }
            return super::antigravity_voice::heard(&line);
        }
        if account.drops && line.contains("session/prompt") {
            return Reaction::default().dies(137);
        }
        let agy = account.running.get_mut(&whose).unwrap();
        let said = agy.read(&line).into_iter();
        said.fold(Reaction::default(), |all, line| all.stdout(&format!("{line}\n")))
    }
}

struct Unpacks;

impl Program for Unpacks {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        let unpacks = command(spec).first().is_some_and(|word| word == "-x");
        unpacks.then(|| Transcript::new(0).input())
    }

    fn read(&self, _spec: &Value, _bytes: &[u8]) -> Reaction {
        Reaction::default()
    }
}

pub(super) struct Antigravity {
    pub(super) world: World,
    pub(super) program: Arc<FakeAgy>,
    pub(super) provider: PluggedProvider,
}

pub(super) async fn antigravity() -> Antigravity {
    let lab = Lab::new(|_| {});
    let helpers = lab.dir.path().join("helpers");
    std::fs::create_dir(&helpers).unwrap();
    for architecture in ["amd64", "arm64"] {
        std::fs::write(
            helpers.join(format!("terminal-linux-{architecture}")),
            b"synthetic terminal",
        )
        .unwrap();
    }
    let wasm = package("harnesses/antigravity/wordperch-antigravity.wasm");
    let info = Box::pin(lab.host.install(wasm)).await.unwrap();
    let runs = info.runs.unwrap();
    assert_eq!(runs.hosts.len(), 4, "{:?}", runs.hosts);
    let host = Installed::new(Some(lab.host.clone()));
    assert_eq!(host.supplied(), [], "off until the owner approves it");
    lab.host.approve(ID, &[]).await.unwrap();
    let program = Arc::new(FakeAgy::default());
    let world = world(lab, &sha256(VENDORS_FILE), Arc::<FakeAgy>::clone(&program)).await;
    assert_eq!(world.vendor.requests(), Vec::<String>::new());
    let provider = world.built().await;
    Antigravity {
        world,
        program,
        provider,
    }
}

impl Antigravity {
    async fn signed_in() -> Self {
        let made = antigravity().await;
        made.sign_in("ann").await;
        made
    }

    pub(super) async fn sign_in(&self, reader: &str) {
        let sign_in = self.provider.begin_sign_in(reader).await.unwrap();
        assert_eq!(
            (sign_in.authorize_url(), sign_in.domain()),
            (PAGE, "accounts.google.com")
        );
        let code = sign_in.prepare(&format!(" {CODE}\n")).unwrap();
        assert_eq!(sign_in.submit(code).await.unwrap(), AccountStatus::Connected);
    }

    fn sessions(&self) -> Vec<Value> {
        let created = self.world.engine.created().into_iter();
        created
            .filter(|spec| command(spec).first().is_some_and(|word| word == "acp"))
            .collect()
    }

    fn sent(&self, method: &str) -> Vec<Value> {
        let inputs = self.world.engine.inputs().into_iter();
        let bytes = inputs.flat_map(|input| input.bytes).collect::<Vec<u8>>();
        let text = String::from_utf8_lossy(&bytes);
        let lines = text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
        lines.filter(|line| line["method"] == method).collect()
    }

    async fn problem(&self) -> Problem {
        self.provider.run(question()).await.unwrap_err().problem
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_reader_signs_in_with_a_pasted_code_and_signs_out_alone() {
    let agy = antigravity().await;
    assert_eq!(agy.provider.status("ann").await.unwrap(), AccountStatus::SignedOut);
    let refused = agy.provider.begin_sign_in("ann").await.unwrap();
    let wrong = refused.submit("4/0another-code".into()).await.unwrap_err();
    assert_eq!(wrong.problem, Problem::SignInFailed);
    assert_eq!(agy.provider.status("ann").await.unwrap(), AccountStatus::SignedOut);

    agy.sign_in("ann").await;
    agy.sign_in("bob").await;
    let volume = |reader| {
        let id = &agy.world.supplied().id;
        agy.world.runtime.volume_name(id, reader).unwrap()
    };
    assert_ne!(volume("ann"), volume("bob"));
    assert!(agy.world.engine.has_volume(&volume("ann")));
    assert_eq!(agy.provider.disconnect("ann").await.unwrap(), Disconnection::Removed);
    assert!(!agy.world.engine.has_volume(&volume("ann")));
    assert!(agy.world.engine.has_volume(&volume("bob")));
    assert_eq!(agy.provider.status("ann").await.unwrap(), AccountStatus::SignedOut);
    assert_eq!(agy.provider.status("bob").await.unwrap(), AccountStatus::Connected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_answers_with_wordperchs_tools_and_the_chosen_model() {
    let agy = Antigravity::signed_in().await;
    agy.program.account().tool = Some("search_book".into());
    assert!(agy.provider.chooses_model());
    assert_eq!(agy.provider.choices("ann"), []);
    let mut request = question();
    request.model = Some(CHOSEN.into());
    let unknown = agy.provider.run(request.clone()).await.unwrap_err();
    assert_eq!(unknown.problem, Problem::Unsupported, "a model nobody listed");

    agy.provider.learn_models("ann").await;
    let choices = agy.provider.choices("ann");
    let named: Vec<_> = choices
        .iter()
        .map(|one| (one.id.as_str(), one.label.as_str()))
        .collect();
    assert_eq!(named, [(FIRST, "Sample Flash"), (CHOSEN, "Sample Pro (High)")]);
    assert_eq!(agy.provider.choices("bob"), []);

    let answer = agy.provider.run(request).await.unwrap();
    let Draft::Prose { text, .. } = answer.draft else {
        panic!("{:?}", answer.draft);
    };
    assert_eq!(text, ANSWER);
    let [chosen] = agy.sent("session/set_config_option").try_into().unwrap();
    assert_eq!(chosen["params"]["value"], CHOSEN);
    let opened = agy.sent("session/new");
    let [listing, chat] = opened.as_slice() else {
        panic!("{opened:?}")
    };
    assert_eq!(listing["params"]["mcpServers"], json!([]));
    assert_eq!(chat["params"]["mcpServers"][0]["name"], "wordperch");
    let [prompt] = agy.sent("session/prompt").try_into().unwrap();
    assert!(prompt.to_string().contains(PASSAGE));

    agy.provider.disconnect("ann").await.unwrap();
    assert_eq!(agy.provider.choices("ann"), []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tool_that_is_not_wordperchs_is_denied_and_ends_the_answer_only_if_it_ran() {
    let agy = Antigravity::signed_in().await;
    for tool in ["run_command", "delete_everything"] {
        agy.program.account().tool = Some(tool.into());
        agy.program.account().unasked = false;
        let answer = agy.provider.run(question()).await.unwrap();
        let Draft::Prose { text, .. } = answer.draft else {
            panic!("{:?}", answer.draft);
        };
        assert_eq!(text, ANSWER, "{tool}");
        agy.program.account().unasked = true;
        assert_eq!(agy.problem().await, Problem::NotAllowed, "{tool}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dropped_connection_is_not_an_answer() {
    let agy = Antigravity::signed_in().await;
    agy.program.account().drops = true;
    assert_eq!(agy.problem().await, Problem::Failed);
    agy.program.account().drops = false;
    agy.provider.run(question()).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_revoked_or_signed_out_account_asks_for_a_sign_in() {
    let agy = Antigravity::signed_in().await;
    agy.program.account().revoked = true;
    assert_eq!(agy.problem().await, Problem::SignedOut);
    agy.provider.learn_models("ann").await;
    assert_eq!(agy.provider.choices("ann"), []);
    agy.program.account().signed_in.clear();
    assert_eq!(agy.provider.status("ann").await.unwrap(), AccountStatus::SignedOut);
    assert_eq!(agy.problem().await, Problem::SignedOut);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_part_of_the_wait_for_an_answer_is_timed() {
    let agy = Antigravity::signed_in().await;
    let trace = wordperch_signals::Trace::fresh();
    let begun = std::time::Instant::now();
    trace.clone().scope(agy.provider.run(question())).await.unwrap();
    let pace = trace.pace();
    let parts = [pace.checks, pace.container, pace.program, pace.session, pace.model];
    let parts = parts.into_iter().map(Option::unwrap);
    assert!(parts.sum::<Duration>() <= begun.elapsed(), "{pace:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_word_reaches_the_reader_while_the_program_is_still_writing() {
    let agy = Antigravity::signed_in().await;
    let (told, mut words) = tokio::sync::mpsc::unbounded_channel();
    let mut request = question();
    request.prose = true;
    request.question = Some(HOLD.into());
    request.on_text = Arc::new(move |piece| drop(told.send(piece.to_owned())));
    let provider = agy.provider.clone();
    let running = tokio::spawn(async move { provider.run(request).await });
    let first = tokio::time::timeout(Duration::from_secs(20), words.recv()).await;
    assert_eq!(first.unwrap().unwrap(), "By ");
    assert!(!running.is_finished());
    running.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_an_answer_ends_the_container() {
    let agy = Antigravity::signed_in().await;
    let before = agy.world.engine.containers();
    let mut request = question();
    request.question = Some(HOLD.into());
    let provider = agy.provider.clone();
    let running = tokio::spawn(async move { provider.run(request).await });
    while agy.sent("session/prompt").is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(agy.world.engine.containers() > before);
    running.abort();
    let gone = async {
        while agy.world.engine.containers() > before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), gone).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_programs_settings_are_written_before_it_starts() {
    let agy = antigravity().await;
    let unpacker = format!("sha256:{}", sha256(b"prepare"));
    agy.world.engine.program(&unpacker, Arc::new(Unpacks));
    agy.sign_in("ann").await;
    let id = agy.world.supplied().id.clone();
    let volume = agy.world.runtime.volume_name(&id, "ann").unwrap();
    let steps = |agy: &Antigravity| {
        let created = agy.world.engine.created().into_iter();
        let mine = created.filter(|spec| spec.to_string().contains(&volume));
        mine.map(|spec| command(&spec).first().cloned().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    agy.provider.run(question()).await.unwrap();
    assert!(
        steps(&agy).ends_with(&["-x".to_owned(), "acp".to_owned()]),
        "{:?}",
        steps(&agy)
    );

    let inputs = agy.world.engine.inputs();
    let placed: Vec<_> = inputs
        .iter()
        .filter(|input| input.command.first().is_some_and(|one| one == "-x"))
        .collect();
    assert_eq!(placed.len(), 2, "before the sign-in and before the answer");
    for input in placed {
        let files = wordperch_agents::tar::read(&input.bytes, 1 << 20).unwrap();
        let settings = files.iter().find(|file| file.path == SETTINGS).unwrap();
        let settings: Value = serde_json::from_slice(&settings.bytes).unwrap();
        assert_eq!(settings["permissions"]["allow"], json!(["mcp(wordperch/*)"]));
        assert_eq!(settings["useG1Credits"], false);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_sandbox_reaches_only_the_declared_hosts() {
    let agy = Antigravity::signed_in().await;
    agy.provider.run(question()).await.unwrap();
    let sessions = agy.sessions();
    let [spec] = sessions.as_slice() else {
        panic!("{sessions:?}")
    };
    let words = command(spec);
    assert!(words.contains(&"--disable-telemetry".to_owned()), "{words:?}");
    assert!(words.contains(&"--sandbox".to_owned()), "{words:?}");
    assert_eq!(spec["Entrypoint"], json!(["/opt/agent/program"]));
    let host = &spec["HostConfig"];
    assert_eq!(
        (&host["ReadonlyRootfs"], &host["CapDrop"]),
        (&json!(true), &json!(["ALL"]))
    );
    assert_eq!(
        (&host["Memory"], &host["PidsLimit"]),
        (&json!(2048_u64 << 20), &json!(256))
    );
    let declarations = agy.world.recipes.declarations(&|_| None);
    let declared = declarations
        .iter()
        .find(|one| one.id == *agy.world.supplied().id)
        .unwrap();
    let egress = &declared.recipe.as_ref().unwrap().egress;
    assert!(
        egress.iter().all(|host| host.ends_with(".googleapis.com")),
        "{egress:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_connects_or_answers_before_an_adult_agrees() {
    let agy = antigravity().await;
    let store = Arc::clone(&agy.world.lab.store);
    let seeded = format!(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
         VALUES('{ANN}','c1',1,'Ann',x'01',1);"
    );
    store
        .write(|db| db.execute_batch(&seeded).map_err(Error::from))
        .unwrap();
    let supplied = agy.world.supplied();
    let disclosure = agreements::of(&supplied.supply).unwrap();
    assert!(disclosure.adults_only);
    assert_eq!(disclosure.points.len(), 4);
    let asking = |disclosure| {
        ReaderProviders::new(Arc::new(agy.provider.clone())).agreeing(Some(Agreements {
            disclosure,
            store: Arc::clone(&store),
        }))
    };
    let readers = asking(disclosure.clone());
    let code = |ending: &str| wordperch_intelligence_api::providers::code(&supplied.id, ending);
    let refusal = |error: Error| {
        let Error::Failure(code) = &error else {
            panic!("{error:?}")
        };
        *code
    };

    let version = disclosure.version.as_str();
    assert_eq!(readers.agreement(ANN).unwrap(), Agreement::NotGiven);
    let begun = readers.begin(ANN, Surface::Phone).await;
    assert_eq!(refusal(begun.err().unwrap()), code("agreement_required"));
    let minor = readers.agree(ANN, version, false).unwrap_err();
    assert_eq!(refusal(minor), code("adults_only"));
    let other = readers.agree(ANN, "another text", true).unwrap_err();
    assert_eq!(refusal(other), code("agreement_changed"));
    assert_eq!(agy.sessions(), Vec::<Value>::new());

    readers.agree(ANN, version, true).unwrap();
    let begun = readers.begin(ANN, Surface::Phone).await.unwrap();
    let status = readers.complete(ANN, Surface::Phone, &begun.id, CODE).await.unwrap();
    assert_eq!(status, AccountStatus::Connected);

    let mut changed = disclosure.clone();
    changed.version = sha256(b"another text");
    let later = asking(changed);
    assert_eq!(later.agreement(ANN).unwrap(), Agreement::Outdated);
    assert_eq!(later.status(ANN).await.unwrap(), AccountStatus::SignedOut);
    assert_eq!(readers.status(ANN).await.unwrap(), AccountStatus::Connected);

    assert!(readers.disconnect(ANN).await.unwrap());
    assert_eq!(readers.agreement(ANN).unwrap(), Agreement::NotGiven);
}

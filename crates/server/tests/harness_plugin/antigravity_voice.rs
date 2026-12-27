use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_agents::sha256;
use wordperch_agents::tar::TarFile;
use wordperch_harness_api::{Conversation, Input, Outcome, Output, Problem, Tools};
use wordperch_intelligence::gate::{self, Receipt};
use wordperch_providers::accounts::{Accounts, Wiring};
use wordperch_providers::plugged::voice::{OFF, OWNER_ONLY};
use wordperch_providers::questions::{Answer, Asked};
use wordperch_providers::{AccountProvider as _, Disconnection};
use wordperch_store::{Error, Store};
use wordperch_testkit::engine::{Program, Reaction, Transcript};
use wordperch_testkit::turns::{ADDRESS, OneTurn, TOKEN};
use wordperch_voice_api::{Behind, LiveTool, LiveTools, Talking, Unmet, VoiceAgent};

use super::antigravity::{Antigravity, First, antigravity};
use super::common::{ANN, BOB};
use super::{PASSAGE, command, question};

struct Plain;

impl Receipt<wordperch_store::Sqlite> for Plain {
    fn sending(&self) -> std::pin::Pin<Box<dyn Future<Output = wordperch_store::Result<()>> + Send + '_>> {
        Box::pin(async { Ok(()) })
    }
    fn ceiling(&self) -> Option<i64> {
        None
    }
    fn reference(&self, _id: &str) {}
    fn settle(&self, _outcome: gate::Outcome) {}
}

pub(super) const BOOK: &str = "b1";
const THREAD: &str = "t1";
const TALK: &str = "talk-1";
const SETTINGS: &str = ".gemini/antigravity-cli/settings.json";
const QUESTION: &str = "Where is the key?";
const REQUEST: &str = include_str!("../../../../tools/dev/opencode/talkerstub/request.txt");
const ANSWER: &str = "By the river.";

fn event(value: &Value) -> String {
    format!("{value}\n")
}

fn signing_in() -> Value {
    json!({"event": "state", "state": "authenticating", "version": "1.5.29", "on": false})
}

#[expect(clippy::indexing_slicing, reason = "a missing field fails the test")]
pub(super) fn started(description: &str, first: First) -> Transcript {
    let told: Value = serde_json::from_str(description).unwrap();
    assert_eq!(told["version"], "1.5.29");
    assert_eq!(told["keys"], json!({"start": "/voice live\r", "stop": "\u{1b}"}));
    assert_eq!(told["pages"][1]["name"], "terms");
    let box_of_terms = &told["pages"][1]["box"];
    assert_eq!(
        (&box_of_terms["button"], &box_of_terms["others"]),
        (&json!("Done"), &json!(["Previous"]))
    );
    assert!(told["answer"].is_boolean(), "only a reader's own answer starts it");
    let refusals = told["phrases"]["refused"].as_array().unwrap();
    assert!(refusals.contains(&json!("Voice is not available for this account or plan.")));
    let failed = |why: &str, line: &str| json!({"event": "failed", "why": why, "line": line, "on": false});
    let ready = json!({"event": "state", "state": "idle", "version": "1.5.29", "on": false});
    let events = match first {
        First::Asks => vec![json!({"event": "answered", "line": "terms", "on": false}), ready],
        First::Settled => vec![ready],
        First::Changed => vec![failed("changed_page", "terms: mark")],
        First::Unknown => vec![failed("unknown_page", "colors")],
        First::SignsIn => vec![signing_in(), ready],
        First::SignedOut => vec![signing_in(), failed("unknown_page", "")],
        First::KeepsSigningIn => vec![signing_in()],
    };
    let said = events.iter().map(event).collect::<String>();
    (0..64)
        .fold(Transcript::new(0).stdout(&said), |held, _| held.input())
        .held()
}

#[expect(clippy::indexing_slicing, reason = "a missing field fails the test")]
pub(super) fn heard(line: &str) -> Reaction {
    let Ok(order) = serde_json::from_str::<Value>(line) else {
        assert_eq!(line, "", "only whole orders arrive");
        return Reaction::default();
    };
    let wrote = |kind: &str, text: &str| {
        let step = json!({"type": kind, "status": "DONE", "content": text}).to_string();
        json!({"event": "transcript", "line": step, "on": false})
    };
    let lines = [
        r#"[2026-12-24T05:56:43-08:00] user: "Hello.""#.to_owned(),
        r#"[2026-12-24T05:56:45-08:00] talker: "Hello! I'm here.""#.to_owned(),
        format!("[2026-12-24T05:56:53-08:00] user: {}", json!(QUESTION)),
        r#"[2026-12-24T05:56:55-08:00] talker: "To find out, I'll look in""#.to_owned(),
    ];
    let asked = REQUEST.replace("%s", &lines.join("\n"));
    let events = match order["do"].as_str().unwrap() {
        "press" => vec![json!({"event": "voice", "on": true})],
        "hush" => vec![json!({"event": "hushed", "on": false})],
        "sound" => vec![
            signing_in(),
            wrote("USER_INPUT", &asked),
            json!({"event": "speaking", "on": true}),
            json!({"event": "sound", "pcm": "AQIDBA==", "on": false}),
            wrote("PLANNER_RESPONSE", ANSWER),
            json!({"event": "speaking", "on": false}),
        ],
        other => panic!("{other}"),
    };
    let events = events.iter();
    events.fold(Reaction::default(), |all, one| all.stdout(&event(one)))
}

pub(super) fn refuses(sentence: &str) -> Reaction {
    let refused = json!({"event": "failed", "why": "refused", "line": sentence, "on": false});
    Reaction::default().stdout(&event(&refused)).exit(1)
}

struct UnpacksLines;

impl Program for UnpacksLines {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        let unpacks = command(spec).first().is_some_and(|word| word == "-x");
        unpacks.then(|| (0..32).fold(Transcript::new(0), |unpacked, _| unpacked.input()))
    }
}

pub(super) struct Booth {
    pub(super) agy: Antigravity,
    pub(super) accounts: Accounts,
    turns: Arc<OneTurn>,
    pub(super) store: Arc<Store>,
    pub(super) id: String,
}

pub(super) fn talk() -> Conversation {
    Conversation {
        instructions: wordperch_intelligence::voice::instructions(&[], false, "en-GB"),
        context: PASSAGE.into(),
        language: "en-GB".into(),
        model: None,
        voice: None,
        offer: None,
        actions: Vec::new(),
        functions: Vec::new(),
        work: String::new(),
        earlier: Vec::new(),
        tools: Tools::default(),
    }
}

#[derive(Debug)]
struct Screen;

impl LiveTools for Screen {
    fn offered(&self) -> Vec<LiveTool> {
        Vec::new()
    }

    fn call(&self, _name: &str, _arguments: &str) -> Result<String, Unmet> {
        Ok(String::new())
    }

    fn opened(&self, _chapter: i64) {}
}

pub(super) fn behind() -> Behind {
    Behind {
        book: Some(BOOK.into()),
        thread: Some(THREAD.into()),
        id: TALK.into(),
        tools: Arc::new(Screen),
    }
}

pub(super) fn code(refused: Result<(), Error>) -> &'static str {
    let refused = refused.unwrap_err();
    let Error::Failure(code) = refused else {
        panic!("{refused:?}")
    };
    code
}

pub(super) async fn booth() -> Booth {
    let agy = antigravity().await;
    agy.sign_in(ANN).await;
    agy.sign_in(BOB).await;
    let store = Arc::clone(&agy.world.lab.store);
    let seeded = format!(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
         VALUES('{ANN}','c1',1,'Ann',x'01',1), ('{BOB}','c1',2,'Bob',x'01',1);"
    );
    store
        .write(|db| db.execute_batch(&seeded).map_err(Error::from))
        .unwrap();
    let turns = Arc::new(OneTurn::default());
    let hosting = agy.world.hosting(Arc::<OneTurn>::clone(&turns)).await;
    let wiring = Wiring {
        store: Arc::clone(&store),
        aead: Arc::new(|| None),
        hosting,
        openrouter_api: String::new(),
        codex_revoke: String::new(),
        relay: Arc::new(|| Box::pin(async { Err(wordperch_agents::Error::refused("no relay")) })),
        keys: wordperch_providers::keys::Keys::of::<wordperch_accounts::Accounts>(),
        settings: wordperch_providers::settings::Settings::of::<wordperch_intelligence::Intelligence>(),
        begun: wordperch_providers::readers::Begun::default(),
    };
    let id = agy.world.supplied().id.clone();
    Booth {
        accounts: Accounts::new(&|_| None, wiring),
        agy,
        turns,
        store,
        id,
    }
}

impl Booth {
    pub(super) async fn voice(&self) -> Arc<dyn VoiceAgent> {
        let [voice] = self.accounts.voices().await.try_into().unwrap();
        assert_eq!(voice.about().id, self.id);
        voice
    }

    fn version(&self) -> String {
        let [shown] = self.accounts.owner_voices().unwrap().try_into().unwrap();
        shown.version
    }

    async fn waiting(&self, reader: &str, owns: bool) -> usize {
        self.accounts.waiting_owner_voices(reader, owns).await.unwrap().len()
    }

    pub(super) fn allow(&self) {
        self.accounts.allow_owner_voice(&self.id, ANN, &self.version()).unwrap();
    }

    pub(super) fn asked(&self) -> Asked {
        self.accounts.question(&self.id, ANN, true).unwrap().unwrap()
    }

    pub(super) fn answer(&self, choice: bool) -> Result<(), Error> {
        let version = self.asked().version;
        self.accounts.answer_question(&self.id, ANN, true, &version, choice)
    }

    pub(super) fn agree(&self) {
        let connections = Arc::clone(&self.accounts.get(&self.id).unwrap().connections);
        let agreed = connections.disclosure().unwrap().version.clone();
        connections.agree(ANN, &agreed, true).unwrap();
    }

    pub(super) async fn on(&self) -> Arc<dyn VoiceAgent> {
        self.allow();
        self.agree();
        self.answer(false).unwrap();
        self.voice().await
    }

    pub(super) async fn refused(&self, reader: &str) -> Option<&'static str> {
        let refusal = self.voice().await.refusal(reader).await;
        refusal.map(|refusal| refusal.code)
    }

    fn unpacks(&self) {
        let unpacker = format!("sha256:{}", sha256(b"prepare"));
        self.agy.world.engine.program(&unpacker, Arc::new(UnpacksLines));
    }

    fn placed(&self) -> Vec<Vec<TarFile>> {
        let inputs = self.agy.world.engine.inputs().into_iter();
        let mut archives = vec![Vec::new()];
        for piece in inputs.filter(|one| one.command.first().is_some_and(|word| word == "-x")) {
            if piece.bytes.is_empty() {
                archives.push(Vec::new());
            } else {
                archives.last_mut().unwrap().extend(&piece.bytes);
            }
        }
        archives.retain(|archive| !archive.is_empty());
        let read = |archive: &Vec<u8>| wordperch_agents::tar::read(archive, 1 << 20).unwrap();
        archives.iter().map(read).collect()
    }

    pub(super) fn calls(&self) -> Vec<Value> {
        let created = self.agy.world.engine.created().into_iter();
        created
            .filter(|spec| spec["Entrypoint"] == json!(["/opt/agent/terminal"]))
            .collect()
    }
}

fn text(files: &[TarFile], path: &str) -> String {
    let file = files.iter().find(|file| file.path == path).unwrap();
    String::from_utf8(file.bytes.clone()).unwrap()
}

#[expect(clippy::indexing_slicing, reason = "a missing field fails the test")]
fn voice_settings(files: &[TarFile]) -> Value {
    let settings: Value = serde_json::from_str(&text(files, SETTINGS)).unwrap();
    settings["voice"].clone()
}

pub(super) async fn problem(voice: &Arc<dyn VoiceAgent>, reader: &str) -> Problem {
    voice.open(reader, talk(), Some(behind())).await.unwrap_err().problem
}

async fn ended(live: &mut Box<dyn Talking>) -> Problem {
    let waiting = async {
        loop {
            match live.heard().await {
                Some(Output::Ended(Outcome::Failed(failure))) => return failure.problem,
                Some(_) => {}
                None => panic!("the conversation closed without a reason"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), waiting).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn voice_is_off_until_the_owner_agrees_and_then_theirs_alone() {
    let booth = booth().await;
    assert_eq!(booth.refused(ANN).await, Some(OFF));
    assert_eq!(booth.refused(BOB).await, Some(OFF));
    let voice = booth.voice().await;
    assert_eq!(problem(&voice, ANN).await, Problem::NotAllowed);

    let [shown] = booth.accounts.owner_voices().unwrap().try_into().unwrap();
    assert_eq!((shown.reader, shown.points.len()), (None, 4));
    assert_eq!(
        booth.waiting(ANN, false).await,
        0,
        "only an owner is told it can be turned on"
    );
    assert_eq!(booth.waiting(ANN, true).await, 0, "the account's own points come first");
    booth.agree();
    assert_eq!(booth.waiting(ANN, true).await, 1);
    assert_eq!(booth.refused(ANN).await, Some(OFF), "being told turns nothing on");
    let allow = |reader: &str, version: &str| booth.accounts.allow_owner_voice(&booth.id, reader, version);
    assert_eq!(code(allow(ANN, "")), "voice_agreement_changed");
    assert_eq!(
        code(booth.accounts.allow_owner_voice("p1", ANN, "")),
        "voice_agent_not_found"
    );
    allow(ANN, &shown.version).unwrap();
    booth.answer(false).unwrap();
    assert_eq!(booth.refused(ANN).await, None);
    assert_eq!((booth.waiting(ANN, true).await, booth.waiting(BOB, true).await), (0, 0));

    assert_eq!(booth.refused(BOB).await, Some(OWNER_ONLY));
    assert_eq!(problem(&voice, BOB).await, Problem::NotAllowed);
    assert_eq!(code(allow(BOB, &shown.version)), OWNER_ONLY, "another admin");
    assert_eq!(booth.calls(), Vec::<Value>::new());

    booth.accounts.end_owner_voice(&booth.id).unwrap();
    assert_eq!(booth.refused(ANN).await, Some(OFF));
    let operator = format!("INSERT INTO server_setting(name, value) VALUES('ai.codex_operator', '{ANN}');");
    booth
        .store
        .write(|db| db.execute_batch(&operator).map_err(Error::from))
        .unwrap();
    assert_eq!(
        code(allow(BOB, &shown.version)),
        OWNER_ONLY,
        "the server knows its owner"
    );
    assert_eq!((booth.waiting(ANN, true).await, booth.waiting(BOB, true).await), (1, 0));
    booth.agy.program.account().signed_in.clear();
    assert_eq!(booth.waiting(ANN, true).await, 0, "an account that isn't connected");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_picked_voice_starts_the_call_and_a_new_pick_waits_for_the_old_call_to_close() {
    let booth = booth().await;
    booth.unpacks();
    let voice = booth.on().await;
    let voices = &voice.abilities().voices;
    let names: Vec<_> = voices.iter().map(|voice| voice.id.as_str()).collect();
    assert_eq!(
        names,
        ["Fola", "Arlo", "Cleo", "Finn", "Gero", "Lora", "Neno", "Olin", "Tari"]
    );
    let described = voices.iter().filter(|voice| voice.description.is_some());
    assert_eq!(described.count(), 1, "only what the vendor says about them");
    assert!(!voice.abilities().typed, "no samples to play");

    let with = |picked: Option<&str>| Conversation {
        voice: picked.map(str::to_owned),
        ..talk()
    };
    let live = voice.open(ANN, with(Some("Arlo")), Some(behind())).await.unwrap();
    let (closed, next) = tokio::join!(live.close(), voice.open(ANN, with(Some("Tari")), Some(behind())));
    let () = closed;
    next.unwrap().close().await;
    for unknown in [None, Some("juniper")] {
        let live = voice.open(ANN, with(unknown), Some(behind())).await.unwrap();
        live.close().await;
    }

    let placed = booth.placed();
    let told: Vec<Value> = placed.iter().map(|files| voice_settings(files)).collect();
    let speaking: Vec<&Value> = told.iter().filter(|voice| voice.is_object()).collect();
    for files in placed.iter().filter(|files| voice_settings(files).is_object()) {
        let tools: Value = serde_json::from_str(&text(files, ".gemini/config/mcp_config.json")).unwrap();
        let loaded = tools.pointer("/mcpServers/wordperch/tools").and_then(Value::as_object);
        assert_eq!(
            loaded.map(serde_json::Map::len),
            Some(29),
            "with every tool, whichever voice"
        );
    }
    let live = json!({"voiceMode": "live", "fullDuplex": false});
    let chosen = |name: &str| json!({"voiceMode": "live", "fullDuplex": false, "voice": name});
    assert_eq!(speaking, [&chosen("Arlo"), &chosen("Tari"), &live, &live]);
    assert_eq!(told.last(), Some(&Value::Null), "nothing stays behind after a call");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_has_the_chats_tools_and_book_and_types_only_the_voice_command() {
    let booth = booth().await;
    booth.unpacks();
    let voice = booth.on().await;
    let mut live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    assert_eq!(
        problem(&voice, ANN).await,
        Problem::Unavailable,
        "one conversation at a time"
    );

    live.say(Input::Audio(vec![0; 960])).await;
    let mut said = Vec::new();
    while said.len() < 4 {
        said.push(live.heard().await.unwrap());
    }
    assert!(
        matches!(&said[0], Output::Heard { text, last: true, .. } if text == QUESTION),
        "{said:?}"
    );
    assert!(
        matches!(&said[1], Output::Audio { answer: 1, pcm } if pcm == &[1, 2, 3, 4]),
        "{said:?}"
    );
    assert!(
        matches!(&said[3], Output::Answer { text, last: true, .. } if text == ANSWER),
        "{said:?}"
    );
    live.close().await;

    let [turn] = booth.turns.opened().try_into().unwrap();
    assert_eq!((turn.reader.as_str(), turn.book.as_deref()), (ANN, Some(BOOK)));
    assert_eq!((turn.thread.as_deref(), turn.id.as_str()), (Some(THREAD), TALK));
    assert_eq!(turn.passage.as_deref(), Some(PASSAGE));
    assert!(
        turn.live.is_some() && turn.spoken,
        "it can draw and act like any other voice"
    );
    assert_eq!(booth.turns.closed(), [TOKEN]);
    assert_eq!(booth.turns.renewed(), 1, "one question, one new budget");

    let [spec] = booth.calls().try_into().unwrap();
    assert_eq!(
        command(&spec)[1..],
        ["/opt/agent/program", "--sandbox", "--effort", "low"]
    );
    assert!(!spec.to_string().contains(TOKEN) && !spec.to_string().contains(PASSAGE));
    assert_eq!(spec["HostConfig"]["ReadonlyRootfs"], true);

    let inputs = booth.agy.world.engine.inputs();
    let orders = inputs
        .iter()
        .filter(|one| one.command.get(1).is_some_and(|word| word == "/opt/agent/program"));
    let orders: Vec<Value> = orders
        .filter_map(|one| serde_json::from_slice(&one.bytes).ok())
        .filter(|order: &Value| order["do"] == "press")
        .collect();
    assert_eq!(orders, [json!({"do": "press", "key": "start"})]);

    let placed = booth.placed();
    let [.., talking, resting] = placed.as_slice() else {
        panic!("{}", placed.len())
    };
    let tools: Value = serde_json::from_str(&text(talking, ".gemini/config/mcp_config.json")).unwrap();
    let server = &tools["mcpServers"]["wordperch"];
    assert!(server["serverUrl"].as_str().unwrap().contains(ADDRESS));
    assert_eq!(server["headers"]["Authorization"], format!("Bearer {TOKEN}"));
    let settings: Value = serde_json::from_str(&text(talking, SETTINGS)).unwrap();
    assert_eq!(settings["permissions"]["allow"], json!(["mcp(wordperch/*)"]));
    assert_eq!(settings["toolPermission"], "request-review");
    assert!(text(talking, ".gemini/config/hooks.json").contains("wordperch-allow /toolCall/name mcp_wordperch_"));
    let rules = text(talking, ".gemini/GEMINI.md");
    assert!(rules.contains("read_passage") && !rules.contains(PASSAGE));
    assert!(
        rules.contains("speak English until they use another language")
            && rules.contains("Never take the language from the book")
    );
    assert_eq!(text(resting, ".gemini/config/mcp_config.json"), "{}");
    assert_eq!(text(resting, ".gemini/GEMINI.md"), "");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reading_the_saved_sign_in_is_waited_for_and_only_a_lasting_one_asks_for_a_new_sign_in() {
    let booth = booth().await;
    let voice = booth.on().await;
    booth.agy.program.account().first = First::SignsIn;
    let live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    live.close().await;
    for first in [First::SignedOut, First::KeepsSigningIn] {
        booth.agy.program.account().first = first;
        assert_eq!(problem(&voice, ANN).await, Problem::SignedOut);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turning_voice_off_ends_the_conversation_that_is_running() {
    let booth = booth().await;
    let voice = booth.on().await;
    let before = booth.agy.world.engine.containers();
    let mut live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    booth.accounts.end_owner_voice(&booth.id).unwrap();
    assert_eq!(ended(&mut live).await, Problem::NotAllowed);
    assert!(live.heard().await.is_none());
    live.close().await;
    assert_eq!(booth.agy.world.engine.containers(), before);
    assert_eq!(problem(&voice, ANN).await, Problem::NotAllowed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_that_stops_answering_or_an_unknown_image_starts_nothing() {
    let booth = booth().await;
    let voice = booth.on().await;
    booth.agy.program.account().signed_in.clear();
    assert_eq!(booth.refused(ANN).await, Some("signed_out"));

    let world = &booth.agy.world;
    let labels =
        json!({"dev.wordperch.agent.program": booth.id, "dev.wordperch.agent.sha256": sha256(super::VENDORS_FILE)});
    world.engine.image(&world.plan().recipe.tag(), labels);
    assert_eq!(
        problem(&voice, ANN).await,
        Problem::Unavailable,
        "an image without the terminal"
    );
    assert_eq!(booth.calls(), Vec::<Value>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_waits_its_turn_and_signing_out_ends_the_conversation() {
    let booth = booth().await;
    let voice = booth.on().await;
    let connections = Arc::clone(&booth.accounts.get(&booth.id).unwrap().connections);
    let asked = || {
        let mut asked = question();
        asked.reader = ANN.into();
        connections.run(ANN, asked, &Plain)
    };
    asked().await.unwrap();
    let mut live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    assert!(asked().await.is_err(), "the account is in a conversation");
    let leaves = Arc::clone(&connections);
    let leaving = tokio::spawn(async move { leaves.disconnect(ANN).await });
    assert_eq!(ended(&mut live).await, Problem::NotAllowed);
    live.close().await;
    leaving.await.unwrap().unwrap();
    assert_eq!(booth.refused(ANN).await, Some("signed_out"));
    assert_eq!(booth.agy.provider.disconnect(ANN).await.unwrap(), Disconnection::Absent);
}

const NOT_YET: &str = "Live mode isn't available in this session.";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_voice_that_is_not_there_yet_gets_one_more_start() {
    let booth = booth().await;
    let voice = booth.on().await;
    let before = booth.agy.world.engine.containers();
    booth.agy.program.account().refusals = vec![NOT_YET];
    let live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    assert_eq!(booth.calls().len(), 2);
    assert_eq!(booth.asked().answer, Answer::Passed(false));
    live.close().await;
    assert_eq!(
        booth.agy.world.engine.containers(),
        before,
        "the first program is gone too"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_refusal_ends_the_start() {
    let booth = booth().await;
    let voice = booth.on().await;
    let before = booth.agy.world.engine.containers();
    booth.agy.program.account().refusals = vec![NOT_YET; 3];
    assert_eq!(problem(&voice, ANN).await, Problem::Unavailable);
    assert_eq!(booth.calls().len(), 2);
    assert_eq!(booth.agy.program.account().refusals.len(), 1);
    assert_eq!(booth.agy.world.engine.containers(), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_refusal_is_final_at_once() {
    let booth = booth().await;
    let voice = booth.on().await;
    booth.agy.program.account().refusals = vec!["Voice is not available in your location."];
    assert_eq!(problem(&voice, ANN).await, Problem::Unavailable);
    assert_eq!(booth.calls().len(), 1);
}

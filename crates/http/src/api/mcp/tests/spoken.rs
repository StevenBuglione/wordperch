use std::future::Future;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use wordperch_harness_api::{Conversation, Input, Output, WorkState};
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::providers::turns::{ToolFn, Turn, Turns as _};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::voice::session::{Incoming, Limits, Outgoing, Reading, SessionCalls as _, Wire};
use wordperch_intelligence_api::voice::{self, Opening};
use wordperch_voice_api::{Abilities, About, Behind, Codes, Opened, Payer, Pending, Refusal, Talking, VoiceAgent};

use super::*;
use crate::Tested;
use crate::api::voice::chat;
use crate::hosts::Talk;

type Tokens = mpsc::UnboundedSender<(String, Conversation)>;

struct Mouth {
    api: Arc<Api<Tested>>,
    about: About,
    abilities: Abilities,
    lines: Mutex<Option<mpsc::UnboundedReceiver<Output>>>,
    said: mpsc::UnboundedSender<Input>,
    opened: Tokens,
}

impl Mouth {
    fn new(
        api: &Arc<Api<Tested>>,
        lines: mpsc::UnboundedReceiver<Output>,
        said: mpsc::UnboundedSender<Input>,
        opened: Tokens,
    ) -> Self {
        Self {
            api: Arc::clone(api),
            about: about(),
            abilities: Abilities {
                typed: true,
                interrupts: true,
                hands_off: true,
                ..Abilities::default()
            },
            lines: Mutex::new(Some(lines)),
            said,
            opened,
        }
    }
}

impl std::fmt::Debug for Mouth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mouth")
    }
}

#[derive(Debug)]
struct Lines(mpsc::UnboundedReceiver<Output>, mpsc::UnboundedSender<Input>);

impl Talking for Lines {
    fn say(&mut self, input: Input) -> Pending<'_, ()> {
        drop(self.1.send(input));
        Box::pin(async {})
    }

    fn heard(&mut self) -> Pending<'_, Option<Output>> {
        Box::pin(self.0.recv())
    }

    fn close(self: Box<Self>) -> Pending<'static, ()> {
        Box::pin(async {})
    }
}

impl VoiceAgent for Mouth {
    fn about(&self) -> &About {
        &self.about
    }

    fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    fn refusal<'a>(&'a self, _: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(async { None })
    }

    fn open<'a>(&'a self, reader: &'a str, talk: Conversation, behind: Option<Behind>) -> Pending<'a, Opened> {
        let behind = behind.unwrap();
        let used: ToolFn = Arc::new(|_| {});
        let turn = Turn {
            reader: reader.to_owned(),
            book: behind.book,
            thread: behind.thread,
            id: behind.id,
            live: Some(behind.tools),
            spoken: true,
        };
        let desk = super::super::super::ai_turns::Desk(Arc::downgrade(&self.api));
        self.opened.send((desk.open(turn, used).token, talk)).unwrap();
        let lines = self.lines.lock().unwrap().take().unwrap();
        let talking: Box<dyn Talking> = Box::new(Lines(lines, self.said.clone()));
        Box::pin(async move { Ok(talking) })
    }
}

struct App {
    incoming: mpsc::Receiver<Incoming>,
    outgoing: mpsc::UnboundedSender<Outgoing>,
}

impl Wire for App {
    fn recv(&mut self) -> impl Future<Output = Option<Incoming>> + Send {
        self.incoming.recv()
    }

    async fn send(&self, frame: Outgoing) {
        drop(self.outgoing.send(frame));
    }
}

trait Stage {
    fn api(&self) -> &Arc<Api<Tested>>;
    fn db(&self) -> &rusqlite::Connection;
}

impl Stage for World {
    fn api(&self) -> &Arc<Api<Tested>> {
        &self.api
    }

    fn db(&self) -> &rusqlite::Connection {
        &self.db
    }
}

struct Spoken<W = World> {
    world: W,
    token: String,
    talk: Conversation,
    voice: mpsc::UnboundedSender<Output>,
    said: mpsc::UnboundedReceiver<Input>,
    to: mpsc::Sender<Incoming>,
    from: mpsc::UnboundedReceiver<Outgoing>,
    turn: u32,
}

fn about() -> About {
    let named = |name: &str| name.to_owned();
    About {
        id: named("simulated"),
        name: named("Simulated"),
        label: named("Simulated voice"),
        monogram: named("S"),
        destination: named("nowhere"),
        supplier: None,
        connects: None,
        kept: None,
        payer: Payer::Nobody,
        asks: false,
        route: named("simulated"),
        provider: named("simulated"),
        account: None,
        sign_in: None,
        codes: Codes::default(),
    }
}

impl Spoken {
    async fn begin(book: Option<&str>) -> Self {
        let world = World::new();
        world.read_into_the_second_chapter();
        Self::open(world, book, None).await
    }
}

fn scope(db: &rusqlite::Connection, book: &str) -> Scope {
    <Tested as Services>::AiScope::read_scope::<crate::Ports<Tested>>(db, "r1", "e1", book).unwrap()
}

impl<W: Stage> Spoken<W> {
    async fn saving(world: W, thread: Option<&str>) -> Self {
        let mut asked = json!({"type": "open", "bookId": LANTERN, "numbered": true, "live": true, "saves": true});
        asked["thread"] = json!(thread);
        let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
            panic!("opens")
        };
        Self::open(world, Some(LANTERN), Some(asked)).await
    }

    async fn open(world: W, book: Option<&str>, asked: Option<voice::Open>) -> Self {
        let (voice, lines) = mpsc::unbounded_channel();
        let (say, said) = mpsc::unbounded_channel();
        let (open, mut opened) = mpsc::unbounded_channel();
        let agent = Mouth::new(world.api(), lines, say, open);
        let read = book.map(|book| scope(world.db(), book));
        let place = read.as_ref().and_then(|read| read.up_to);
        let past = match &asked {
            Some(asked) => Some(chat::past(world.api(), "r1", asked, place, &agent).await.ok().unwrap()),
            None => None,
        };
        let (saves, earlier, model) = past.map_or_default(|past| (past.saves, past.earlier, past.model));
        let remembers = book.is_some() && asked.as_ref().is_some_and(|asked| asked.saves);
        let thread = asked.and_then(|asked| asked.thread);
        let mut talk = Talk::<Tested> {
            id: wordperch_store::uuid().unwrap(),
            known: None,
            backing: None,
            tasks: Arc::clone(world.api().threads().ok().unwrap().tasks()),
            agent: Arc::new(agent),
            reader: "r1".into(),
            book: book.map(str::to_owned),
            title: book.map_or_else(String::new, |_| "The Lantern".into()),
            passage: String::new(),
            read,
            saves,
            thread,
            earlier,
            model,
            shows: true,
            spoken: true,
            language: "en".into(),
            voice: None,
            actions: wordperch_harness_api::ACTIONS.map(str::to_owned).to_vec(),
            floor: world.api().floor.clone(),
            numbered: true,
            reading: Reading {
                href: "two".into(),
                offset: 100,
                until: None,
                tracked: book.is_some(),
                signed_in: Arc::new(|| true),
            },
            live: true,
            limits: Limits::default(),
        };
        let (to, incoming) = mpsc::channel(16);
        let (outgoing, from) = mpsc::unbounded_channel();
        let api = Arc::clone(world.api());
        tokio::spawn(async move {
            let mut app = App { incoming, outgoing };
            let space = if remembers {
                chat::space(&api, "r1", LANTERN, talk.thread.as_deref(), &talk.id).await
            } else {
                None
            };
            let (_ledger, known) = space.unzip();
            talk.known = known.flatten();
            <Tested as Services>::AiVoiceSession::talk::<crate::Ports<Tested>>(talk, &mut app).await;
        });
        let (token, talk) = opened.recv().await.unwrap();
        let mut spoken = Self {
            world,
            token,
            talk,
            voice,
            said,
            to,
            from,
            turn: 0,
        };
        let connected = spoken.frame().await;
        assert_eq!(
            (&connected["type"], &connected["shows"]),
            (&json!("connected"), &json!(book.is_some()))
        );
        spoken.app(json!({"type": "listen"})).await;
        spoken
    }

    async fn frame(&mut self) -> Value {
        loop {
            if let Outgoing::Text(text) = self.from.recv().await.unwrap() {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    async fn until(&mut self, kind: &str) -> Vec<Value> {
        let mut frames = Vec::new();
        loop {
            let next = tokio::time::timeout(Duration::from_secs(10), self.frame()).await;
            let frame = next.unwrap_or_else(|_| panic!("no {kind} after {frames:?}"));
            let found = frame["type"] == kind;
            frames.push(frame);
            if found {
                return frames;
            }
        }
    }

    async fn app(&self, message: Value) {
        self.to.send(Incoming::Text(message.to_string())).await.unwrap();
    }

    async fn reader_says(&mut self, words: &str) {
        self.turn += 1;
        let (turn, text) = (self.turn, words.to_owned());
        self.voice.send(Output::Heard { turn, text, last: true }).unwrap();
        self.until("heard").await;
    }

    async fn agent(&mut self, state: WorkState) {
        let id = format!("turn-{}", self.turn);
        self.voice.send(Output::Work { id, state }).unwrap();
        let on = state == WorkState::Started;
        assert_eq!(self.until("working").await.pop().unwrap()["on"], on);
    }

    fn answers(&self, text: &str, last: bool) {
        let (answer, text) = (self.turn, text.to_owned());
        self.voice.send(Output::Answer { answer, text, last }).unwrap();
    }

    fn calls(&self, tool: &'static str, arguments: &Value) -> JoinHandle<Value> {
        let (api, bearer) = (Arc::clone(self.world.api()), format!("Bearer {}", self.token));
        let params = json!({"name": tool, "arguments": arguments});
        let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}).to_string();
        tokio::spawn(async move {
            let (status, body) = Box::pin(turn_answer(&api, &bearer, message.as_bytes())).await;
            let body: Value = serde_json::from_str(&body.unwrap()).unwrap();
            assert_eq!(status, 200, "{body}");
            body["result"].clone()
        })
    }

    async fn next_said(&mut self) -> Input {
        tokio::time::timeout(Duration::from_secs(10), self.said.recv())
            .await
            .unwrap()
            .unwrap()
    }
}

fn ties(label: &str) -> Value {
    json!({"picture": "web", "kind": "ties", "nodes": [{"name": "Mara"}, {"name": "Jory Vale"}],
        "links": [{"from": "Jory Vale", "to": "Mara", "label": label}]})
}

fn lamps() -> Value {
    json!({"picture": "bells", "kind": "count", "summary": "the bell rings more each day", "one": "ring", "many": "rings",
        "start": 1, "every": 1, "unit": "days", "end": 9,
        "control": {"label": "rings each day", "value": 2, "min": 1, "max": 9, "step": 1}})
}

#[tokio::test]
async fn a_reader_asks_aloud_for_a_chapter_and_hears_it_is_done_only_after_the_app_says_so() {
    let mut spoken = Spoken::begin(Some(LANTERN)).await;
    let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"});
    let (_, listed) = spoken.world.rpc(&spoken.token, &list).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
    for tool in [
        "go_to_chapter",
        "write_note",
        "undo_last",
        "show",
        "change",
        "point",
        "ask",
        "get_chapter",
    ] {
        assert!(names.contains(&tool), "{tool} is missing from {names:?}");
    }
    assert_eq!(names.len(), 21);
    assert_eq!(spoken.talk.actions, Vec::<String>::new(), "the voice itself can't act");

    spoken.reader_says("Could you take me to chapter one?").await;
    spoken.agent(WorkState::Started).await;
    let moving = spoken.calls("go_to_chapter", &json!({"chapter": 1}));
    let action = spoken.until("action").await.pop().unwrap();
    assert_eq!(
        (&action["action"], &action["place"]),
        (&json!("chapter"), &json!({"href": "one", "offset": 0}))
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!moving.is_finished(), "the agent waits for the app");

    spoken
        .app(json!({"type": "performed", "id": action["id"], "done": true, "href": "one", "offset": 0, "playing": false}))
        .await;
    let told = moving.await.unwrap();
    assert_eq!(
        (&told["isError"], &told["structuredContent"]["state"]),
        (&json!(false), &json!("done"))
    );
    spoken.agent(WorkState::Finished).await;
    spoken.answers("You're at the start of chapter one.", true);
    let frames = spoken.until("answer").await;
    assert_eq!(frames.len(), 1, "the app's own confirmation came first: {frames:?}");
}

#[tokio::test]
async fn an_action_the_app_couldnt_do_is_never_reported_as_done() {
    let mut spoken = Spoken::begin(Some(LANTERN)).await;
    spoken.reader_says("Go to chapter one.").await;
    spoken.agent(WorkState::Started).await;
    let moving = spoken.calls("go_to_chapter", &json!({"chapter": 1}));
    let action = spoken.until("action").await.pop().unwrap();
    spoken
        .app(json!({"type": "performed", "id": action["id"], "done": false}))
        .await;
    assert_eq!(moving.await.unwrap()["isError"], true);
    let unasked = spoken.calls("bookmark_passage", &json!({}));
    assert_eq!(
        unasked.await.unwrap()["structuredContent"]["error"],
        "voice_action_not_asked"
    );
}

#[tokio::test]
async fn the_agent_draws_while_the_voice_talks_and_stops_with_the_reader() {
    let mut spoken = Spoken::begin(Some(LANTERN)).await;
    spoken.reader_says("Show me how Jory Vale knows Mara.").await;
    spoken.agent(WorkState::Started).await;
    spoken.answers("Let me look at Jory Vale. ", false);
    let known = spoken.until("show").await.pop().unwrap();
    assert_eq!(known["source"], "known", "the book's own picture fills the wait");

    let looked = spoken.calls("get_chapter", &json!({"chapter": 2}));
    let looking = spoken.until("show").await;
    assert!(
        looking
            .iter()
            .any(|frame| frame["type"] == "working" && frame["chapter"] == 2),
        "{looking:?}"
    );
    assert_eq!(looked.await.unwrap()["isError"], false);

    let asked = Instant::now();
    let shown = spoken.calls("show", &ties("rings for her"));
    let picture = spoken.until("show").await.pop().unwrap();
    let delay = asked.elapsed();
    assert_eq!(
        (&picture["surface"], &picture["answer"]),
        (&json!("agent-web"), &json!(1))
    );
    assert_eq!(shown.await.unwrap()["isError"], false);
    assert!(
        delay < Duration::from_millis(500),
        "{delay:?} from the agent's call to the app"
    );
    let later = spoken.calls("show", &ties("saves Corvane")).await.unwrap();
    assert_eq!(later["structuredContent"]["error"], "past_the_readers_place");

    spoken.app(json!({"type": "cancel"})).await;
    spoken.until("stopped").await;
    let after = spoken.calls("show", &ties("rings again")).await.unwrap();
    assert_eq!(after["structuredContent"]["error"], "stopped");
    let after = spoken.calls("bookmark_passage", &json!({})).await.unwrap();
    assert_eq!(after["structuredContent"]["error"], "voice_action_not_asked");
}

#[tokio::test]
async fn a_control_the_reader_moved_keeps_its_value_and_a_tap_is_their_next_question() {
    let mut spoken = Spoken::begin(Some(LANTERN)).await;
    spoken.reader_says("Show me the bell.").await;
    spoken.agent(WorkState::Started).await;
    assert_eq!(spoken.calls("show", &lamps()).await.unwrap()["isError"], false);
    spoken.answers("Here it is.", true);
    spoken.until("show").await;
    spoken
        .app(json!({"type": "touch", "surface": "agent-bells", "thing": "control", "value": 5, "words": ""}))
        .await;
    assert_eq!(
        spoken.next_said().await,
        Input::Noticed("The reader set “rings each day” to 5.".into())
    );
    let changed = spoken
        .calls("change", &json!({"picture": "bells", "time": 3}))
        .await
        .unwrap();
    assert_eq!(changed["isError"], false);
    let picture = spoken.until("show").await.pop().unwrap();
    let data = &picture["messages"][0]["createSurface"]["dataModel"];
    assert_eq!(
        (data["control"]["value"].as_f64(), data["time"].as_f64()),
        (Some(5.0), Some(3.0))
    );
    spoken
        .app(json!({"type": "touch", "surface": "agent-bells", "thing": "word:bell", "words": "Tell me about the bell."}))
        .await;
    assert_eq!(spoken.next_said().await, Input::Text("Tell me about the bell.".into()));
}

#[tokio::test]
async fn a_conversation_about_no_book_has_no_book_no_pictures_and_no_actions() {
    let mut spoken = Spoken::begin(None).await;
    let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"});
    let (_, listed) = spoken.world.rpc(&spoken.token, &list).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert_eq!(names, ["search_library", "read_conversation"]);
    assert_eq!(spoken.talk.context, "The reader has no book open here.");
    spoken.reader_says("Hello.").await;
    spoken.answers("Hello.", true);
    assert_eq!(spoken.until("answer").await.pop().unwrap()["text"], "Hello.");
}

mod remembering;

impl World {
    fn reading() -> Self {
        let world = Self::new();
        world.read_into_the_second_chapter();
        world
    }

    fn chat(&self, thread: &str) -> Vec<(String, String)> {
        let sql = "SELECT role, parts FROM ai_message WHERE thread_id=? ORDER BY seq";
        let mut statement = self.db.prepare(sql).unwrap();
        let rows = statement.query_map([thread], |row| Ok((row.get(0)?, row.get(1)?)));
        rows.unwrap().map(Result::unwrap).collect()
    }

    fn texts(&self, thread: &str) -> Vec<(String, String)> {
        let chat = self.chat(thread).into_iter();
        chat.map(|(role, parts)| {
            let parts: Value = serde_json::from_str(&parts).unwrap();
            (role, parts[0]["text"].as_str().unwrap().to_owned())
        })
        .collect()
    }
}

fn line(role: &str, text: &str) -> (String, String) {
    (role.to_owned(), text.to_owned())
}

#[tokio::test]
async fn a_live_talk_is_saved_as_it_happens_and_goes_on_in_the_same_chat() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    assert_eq!(spoken.talk.earlier, Vec::new());
    spoken.reader_says("Who is Mara?").await;
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    assert_eq!(spoken.world.texts(&thread), [line("reader", "Who is Mara?")]);

    spoken.answers("Mara keeps the lamp.", true);
    spoken.until("answer").await;
    let drawn = spoken.calls("show", &ties("knows")).await.unwrap();
    assert_eq!(drawn["isError"], false, "{drawn}");
    spoken.until("show").await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 20})).await;

    spoken.reader_says("And Jory?").await;
    spoken.answers("Jory rows out every evening.", false);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 2, "at": 9})).await;
    spoken.app(json!({"type": "cancel"})).await;
    spoken.until("stopped").await;
    spoken.app(json!({"type": "text", "text": "Where to?"})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        spoken.world.texts(&thread),
        [
            line("reader", "Who is Mara?"),
            line("assistant", "Mara keeps the lamp."),
            line("reader", "And Jory?"),
            line("assistant", "Jory rows…"),
            line("reader", "Where to?"),
        ],
        "only what was heard, in the order it was said"
    );
    let parts: Value = serde_json::from_str(&spoken.world.chat(&thread)[1].1).unwrap();
    assert_eq!(
        (&parts[1]["type"], &parts[1]["kind"]),
        (&json!("card"), &json!("picture"))
    );

    let again = Spoken::saving(spoken.world, Some(&thread)).await;
    let known: Vec<&str> = again.talk.earlier.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(known.len(), 5);
    assert_eq!(known[0], "Who is Mara?");
    assert!(known[3].starts_with("Jory rows…"), "{}", known[3]);
}

#[tokio::test]
async fn a_chat_deleted_during_a_talk_stays_deleted() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who is Mara?").await;
    spoken.until("saved").await;
    let delete = "DELETE FROM ai_thread";
    spoken.world.db.execute(delete, []).unwrap();
    spoken.reader_says("And Jory?").await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    let left = "SELECT (SELECT count(*) FROM ai_thread) + (SELECT count(*) FROM ai_message)";
    let left: i64 = spoken.world.db.query_row(left, [], |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn an_agent_that_finishes_as_the_reader_talks_over_it_leaves_only_what_was_heard() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who is Mara?").await;
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    spoken.agent(WorkState::Started).await;
    spoken.answers("Mara keeps the lamp. ", false);
    spoken.until("answer").await;
    let voice = spoken.voice.clone();
    let heard = |text: &str, last| Output::Heard {
        turn: 2,
        text: text.into(),
        last,
    };
    voice.send(heard("Wait", false)).unwrap();
    voice
        .send(Output::Work {
            id: "turn-1".into(),
            state: WorkState::Finished,
        })
        .unwrap();
    voice
        .send(Output::Answer {
            answer: 1,
            text: "Jory loves her.".into(),
            last: true,
        })
        .unwrap();
    voice.send(heard("Wait, who?", true)).unwrap();
    let frames = spoken.until("heard").await;
    assert!(frames.iter().any(|frame| frame["type"] == "speech"));
    let frames = spoken.until("heard").await;
    assert!(frames.iter().all(|frame| frame["type"] != "answer"), "{frames:?}");
    spoken.app(json!({"type": "played", "answer": 1, "at": 4})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        spoken.world.texts(&thread),
        [
            line("reader", "Who is Mara?"),
            line("assistant", "Mara…"),
            line("reader", "Wait, who?"),
        ]
    );
}

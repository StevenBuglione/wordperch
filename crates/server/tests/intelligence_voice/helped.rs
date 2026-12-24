use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use wordperch_harness_api::{Conversation, EarlierMessage, Input, Output, Speaker};
use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::voice::session::{Backing, Outgoing, Question};
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::{Abilities, About, Behind, Codes, Opened, Payer, Pending, Refusal, Talking, VoiceAgent};

use crate::actions::{library, reading};
use crate::agents::endpoint;
use crate::world::{Device, run};

type Reply = Result<String, String>;

struct Desk {
    asked: mpsc::UnboundedSender<(Question, oneshot::Sender<Reply>)>,
    stopped: Mutex<Vec<String>>,
}

impl Backing for Desk {
    fn ask(&self, question: Question) -> BoxFuture<'static, Reply> {
        let (reply, answered) = oneshot::channel();
        drop(self.asked.send((question, reply)));
        Box::pin(async move {
            assert!(wordperch_signals::current().is_some(), "its records join the talk's");
            answered.await.unwrap_or_else(|_| Err(String::new()))
        })
    }

    fn stop(&self, id: &str) {
        self.stopped.lock().unwrap().push(id.to_owned());
    }
}

#[derive(Debug)]
struct Voice {
    about: About,
    abilities: Abilities,
    lines: Mutex<Option<mpsc::UnboundedReceiver<Output>>>,
    said: mpsc::UnboundedSender<Input>,
    opened: mpsc::UnboundedSender<Conversation>,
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

impl VoiceAgent for Voice {
    fn about(&self) -> &About {
        &self.about
    }

    fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    fn refusal<'a>(&'a self, _: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(async { None })
    }

    fn open<'a>(&'a self, _: &'a str, talk: Conversation, _: Option<Behind>) -> Pending<'a, Opened> {
        drop(self.opened.send(talk));
        let lines = self.lines.lock().unwrap().take().unwrap();
        let talking: Box<dyn Talking> = Box::new(Lines(lines, self.said.clone()));
        Box::pin(async move { Ok(talking) })
    }
}

struct Scene {
    device: Device,
    desk: Arc<Desk>,
    asked: mpsc::UnboundedReceiver<(Question, oneshot::Sender<Reply>)>,
    voice: mpsc::UnboundedSender<Output>,
    said: mpsc::UnboundedReceiver<Input>,
    offered: Conversation,
    _world: crate::world::World,
}

fn about() -> About {
    let named = |name: &str| name.to_owned();
    About {
        id: named("server"),
        name: named("Server"),
        label: named("Server voice"),
        monogram: named("S"),
        destination: named("nowhere"),
        supplier: None,
        connects: None,
        kept: None,
        payer: Payer::Nobody,
        asks: false,
        route: named("server"),
        provider: named("server"),
        account: None,
        sign_in: None,
        codes: Codes::default(),
    }
}

impl Scene {
    async fn begin() -> Self {
        Self::opened(true).await
    }

    async fn opened(helped: bool) -> Self {
        let world = library().await;
        run(
            &world.store,
            "UPDATE reading_resource SET text='Chapter One' || char(10) || 'Mara rowed to the lighthouse' WHERE href='c1.xhtml';
             UPDATE reading_resource SET text='Chapter Three' || char(10) || 'Corin drowned' WHERE href='c3.xhtml';
             UPDATE reading_block SET end_utf16=40 WHERE id='p2';
             DELETE FROM reading_block WHERE id='p3';
             UPDATE confirmed_reading_range SET end_utf16=40 WHERE href='c1.xhtml';",
        );
        let (voice, lines) = mpsc::unbounded_channel();
        let (say, said) = mpsc::unbounded_channel();
        let (open, mut opened) = mpsc::unbounded_channel();
        let (ask, asked) = mpsc::unbounded_channel();
        let desk = Arc::new(Desk {
            asked: ask,
            stopped: Mutex::default(),
        });
        let agent = Arc::new(Voice {
            about: about(),
            abilities: Abilities {
                typed: true,
                interrupts: true,
                functions: true,
                actions: vec!["bookmark".into()],
                ..Abilities::default()
            },
            lines: Mutex::new(Some(lines)),
            said: say,
            opened: open,
        });
        let mut device = if helped {
            world.helped(agent, Arc::<Desk>::clone(&desk), reading(0))
        } else {
            world.shown(agent, reading(0))
        };
        let offered = opened.recv().await.unwrap();
        assert_eq!(device.json().await["type"], "connected");
        Self {
            device,
            desk,
            asked,
            voice,
            said,
            offered,
            _world: world,
        }
    }

    fn hears(&self, turn: u32, words: &str) {
        let (text, last) = (words.to_owned(), !words.is_empty());
        self.voice.send(Output::Heard { turn, text, last }).unwrap();
    }

    fn calls(&self, answer: u32, call: &str, arguments: &Value) {
        self.uses("ask_agent", answer, call, arguments);
    }

    fn uses(&self, name: &str, answer: u32, call: &str, arguments: &Value) {
        let called = Output::Called {
            answer,
            call: call.into(),
            name: name.into(),
            arguments: arguments.to_string(),
        };
        self.voice.send(called).unwrap();
    }

    async fn asks(&mut self, turn: u32, words: &str) -> (Question, oneshot::Sender<Reply>) {
        self.hears(turn, "");
        self.hears(turn, words);
        self.calls(turn, &format!("call-{turn}"), &json!({"question": words}));
        while self.until("working").await["on"] != true {}
        self.asked.recv().await.unwrap()
    }

    async fn until(&mut self, kind: &str) -> Value {
        loop {
            let frame = self.device.json().await;
            if frame["type"] == kind {
                return frame;
            }
        }
    }

    async fn returned(&mut self) -> (String, String) {
        loop {
            let said = tokio::time::timeout(Duration::from_secs(10), self.said.recv()).await;
            if let Input::Returned { call, text } = said.unwrap().unwrap() {
                return (call, text);
            }
        }
    }
}

const ENGLISH: &str = "The reader uses WordPerch in English, so speak English until they use another language.";

fn picture(quote: &str) -> String {
    json!({"picture": "page", "kind": "passage", "quote": quote}).to_string()
}

#[tokio::test]
async fn the_owners_voice_asks_the_readers_agent_and_says_its_answer() {
    let mut scene = Scene::begin().await;
    let functions: Vec<_> = scene
        .offered
        .functions
        .iter()
        .map(|one| (one.name.as_str(), one.waits))
        .collect();
    assert_eq!(functions, [("ask_agent", true)], "the agent draws, not the voice");
    assert_eq!(scene.offered.actions, ["bookmark"]);
    assert!(scene.offered.instructions.contains("ask_agent") && scene.offered.instructions.contains("bookmark"));
    assert!(
        scene.offered.instructions.contains(ENGLISH),
        "{}",
        scene.offered.instructions
    );

    let (question, reply) = scene.asks(1, "Where did Mara row?").await;
    assert_eq!(question.text, "Where did Mara row?");
    assert!(question.aloud.guide.contains("aloud"), "{}", question.aloud.guide);
    assert!(question.aloud.guide.contains(ENGLISH), "{}", question.aloud.guide);
    let tools: Vec<_> = question
        .aloud
        .tools
        .offered()
        .into_iter()
        .map(|tool| tool.name)
        .collect();
    assert_eq!(tools, ["show", "change", "point", "ask"]);
    question
        .aloud
        .tools
        .call("show", &picture("Mara rowed to the lighthouse"))
        .unwrap();
    reply.send(Ok("To the lighthouse.".into())).unwrap();
    let (call, text) = scene.returned().await;
    assert_eq!(call, "call-1");
    assert!(text.ends_with("To the lighthouse."), "{text}");
    assert!(text.contains("in the language the reader just used"), "{text}");
    assert_eq!(scene.until("working").await["on"], false);
    let late = question
        .aloud
        .tools
        .call("show", &picture("Mara rowed to the lighthouse"));
    assert_eq!(late.unwrap_err().reason, "stopped", "a finished turn can't draw");
}

#[tokio::test]
async fn a_question_shows_or_is_asked_aloud_and_one_with_a_name_ahead_is_only_warned_about() {
    let mut scene = Scene::opened(false).await;
    let ask = |text: &str| json!({"picture": "page", "text": text, "choices": ["Dos", "Tres"]});
    let page = json!({"picture": "page", "kind": "passage", "quote": "Mara rowed to the lighthouse"});
    scene.uses("show", 1, "call-1", &page);
    scene.uses("ask", 1, "call-2", &ask("¿Cuántas noches?"));
    scene.until("show").await;
    let shown = scene.until("show").await;
    let question = &shown["messages"][0]["createSurface"]["dataModel"]["ask"]["text"];
    assert_eq!(question, "¿Cuántas noches?");
    scene.uses("ask", 1, "call-3", &ask("¿Corin lo sabía?"));
    let told = tokio::time::timeout(Duration::from_secs(10), scene.said.recv()).await;
    let Input::Noticed(note) = told.unwrap().unwrap() else {
        panic!("a name ahead never makes the voice speak");
    };
    assert!(note.contains("don't hint at it"), "{note}");
    assert!(
        !note.contains("Corin") && !note.contains("drowned") && !note.contains("aloud"),
        "{note}"
    );
    let gone = json!({"picture": "gone", "text": "¿Cuántas noches?"});
    scene.uses("ask", 1, "call-4", &gone);
    let (call, text) = scene.returned().await;
    assert_eq!(call, "call-4", "the one that was shown is never returned");
    assert!(text.contains("Ask it aloud"), "{text}");
}

#[tokio::test]
async fn talking_over_the_wait_stops_the_agent_and_its_answer_is_never_said() {
    let mut scene = Scene::begin().await;
    let (first, reply) = scene.asks(1, "Where did Mara row?").await;
    let (second, answer) = scene.asks(2, "No, who is Jory?").await;
    assert_eq!(*scene.desk.stopped.lock().unwrap(), std::slice::from_ref(&first.id));
    assert!(first.over.load(std::sync::atomic::Ordering::Acquire));
    let drawn = first.aloud.tools.call("show", &picture("Mara rowed to the lighthouse"));
    assert_eq!(drawn.unwrap_err().reason, "stopped");
    drop(reply.send(Ok("To the lighthouse.".into())));
    answer.send(Ok("The keeper.".into())).unwrap();
    let (call, text) = scene.returned().await;
    assert_eq!(call, "call-2");
    assert!(text.ends_with("The keeper."), "{text}");

    let (third, _reply) = scene.asks(3, "And Mara?").await;
    scene.device.say(json!({"type": "cancel"})).await;
    scene.until("stopped").await;
    assert_eq!(*scene.desk.stopped.lock().unwrap(), [first.id, third.id.clone()]);
    let (last, _reply) = scene.asks(4, "Once more.").await;
    scene.device.say(json!({"type": "end"})).await;
    scene.until("ended").await;
    assert_eq!(
        scene.desk.stopped.lock().unwrap().last(),
        Some(&last.id),
        "{}",
        second.id
    );
}

#[tokio::test]
async fn a_noise_during_the_wait_leaves_the_agent_drawing_and_its_answer_comes_after_it() {
    let mut scene = Scene::begin().await;
    let (question, reply) = scene.asks(1, "Where did Mara row?").await;
    scene.hears(2, "");
    while scene.until("speech").await["turn"] != 2 {}
    let tools = &question.aloud.tools;
    tools.call("show", &picture("Mara rowed to the lighthouse")).unwrap();
    reply.send(Ok("To the lighthouse.".into())).unwrap();
    let early = tokio::time::timeout(Duration::from_millis(100), scene.returned()).await;
    assert!(early.is_err(), "not while the reader may be speaking");
    let nothing = Output::Heard {
        turn: 2,
        text: String::new(),
        last: true,
    };
    scene.voice.send(nothing).unwrap();
    assert!(scene.returned().await.1.ends_with("To the lighthouse."));
    assert_eq!(*scene.desk.stopped.lock().unwrap(), Vec::<String>::new());
    let answer = Output::Answer {
        answer: 2,
        text: "To the lighthouse.".into(),
        last: true,
    };
    scene.voice.send(answer).unwrap();
    let shown = scene.until("show").await;
    assert_eq!((&shown["surface"], &shown["answer"]), (&json!("agent-page"), &json!(2)));
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_call_leaves_one_line_of_times_in_the_log_and_none_of_its_words() {
    let log = Log::default();
    let written = log.clone();
    let lines = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || written.clone());
    let listening = tracing::subscriber::set_default(lines.finish());
    let mut scene = Scene::begin().await;
    let (question, reply) = scene.asks(1, "Where did Mara row?").await;
    let step = |state: &str| json!({"callId": "call-7", "tool": "show", "label": "Draws", "state": state});
    for state in ["running", "done"] {
        question.aloud.tools.used(&step(state).to_string());
    }
    reply.send(Ok("To the lighthouse.".into())).unwrap();
    scene.returned().await;
    let pcm = vec![0; 4_800];
    scene.voice.send(Output::Audio { answer: 1, pcm }).unwrap();
    scene.until("speaking").await;
    assert!(matches!(scene.device.next().await, Outgoing::Binary(_)));
    scene.device.say(json!({"type": "end"})).await;
    scene.until("ended").await;
    drop(listening);
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = log.lines().filter(|line| line.contains("a live talk ended")).collect();
    let [line] = lines.as_slice() else { panic!("{log}") };
    for told in [
        "INFO",
        "ending=\"ended\"",
        "ready_ms=",
        "replies=1",
        "reply_worst_ms=",
        "tool_calls=1",
        "tools_ms=",
    ] {
        assert!(line.contains(told), "{told}: {line}");
    }
    assert!(!line.contains("Mara") && !line.contains("lighthouse"), "{line}");
    assert!(
        !line.contains("microphone_wait_ms"),
        "this voice keeps no microphone waiting"
    );
}

#[tokio::test]
async fn an_agent_that_cant_answer_is_admitted_and_never_guessed() {
    let mut scene = Scene::begin().await;
    let (_, reply) = scene.asks(1, "Where did Mara row?").await;
    reply.send(Err(String::new())).unwrap();
    let (_, text) = scene.returned().await;
    assert!(
        text.contains("couldn't answer") && text.contains("don't guess"),
        "{text}"
    );
    scene.hears(2, "");
    scene.hears(2, "Hm");
    scene.calls(2, "call-2", &json!({"question": "  "}));
    let (call, text) = scene.returned().await;
    assert!(call == "call-2" && text.contains("empty"), "{text}");
    assert!(scene.asked.try_recv().is_err(), "nothing was asked");
}

#[tokio::test]
async fn the_owners_real_voice_goes_on_with_the_chat_and_the_agent_behind_it() {
    let world = library().await;
    let server = VoiceServer::realtime().await.unwrap();
    let past = |speaker, text: &str| EarlierMessage {
        speaker,
        text: text.into(),
    };
    let earlier = || {
        vec![
            past(Speaker::Reader, "Who has the \"key\"?"),
            past(Speaker::Agent, "Jory.\n\nHe keeps it."),
        ]
    };
    let (asked, _asks) = mpsc::unbounded_channel();
    let desk: Arc<dyn Backing> = Arc::new(Desk {
        asked,
        stopped: Mutex::default(),
    });
    for (earlier, backing) in [
        (earlier(), None),
        (Vec::new(), Some(Arc::clone(&desk))),
        (earlier(), Some(desk)),
    ] {
        let agent = endpoint(&server, Some(KEY)).await;
        let mut device = world.goes_on(agent, earlier, backing);
        assert_eq!(device.json().await["type"], "connected");
        device.say(json!({"type": "end"})).await;
        device.ended("ended").await;
    }
    let heard = server.heard().iter().map(ToString::to_string).collect::<String>();
    assert!(heard.contains("He keeps it.") && heard.contains("ask_agent"), "{heard}");
}

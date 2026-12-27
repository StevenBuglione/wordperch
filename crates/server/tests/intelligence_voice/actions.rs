use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use wordperch_harness_api::{ACTIONS, Conversation, Input, Output, WorkState};
use wordperch_intelligence::tasks::model::Event;
use wordperch_intelligence::tasks::store::Subscription;
use wordperch_intelligence::voice::session::{Limits, Lost, Reading};
use wordperch_intelligence::voice::{Incoming, Outgoing};
use wordperch_voice_api::checks::speech;
use wordperch_voice_api::{Abilities, About, Behind, Codes, Opened, Payer, Pending, Refusal, Talking, VoiceAgent};

use crate::agents::endpoint;
use crate::world::{Device, World, query, run, world};
use wordperch_testkit::voice::{KEY, VoiceServer};

#[derive(Debug)]
struct Scripted {
    about: About,
    abilities: Abilities,
    lines: std::sync::Mutex<Option<Lines>>,
}

pub(crate) struct Script {
    pub(crate) agent: mpsc::UnboundedSender<Output>,
    pub(crate) said: mpsc::UnboundedReceiver<Input>,
    pub(crate) voice: Arc<dyn VoiceAgent>,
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

impl VoiceAgent for Scripted {
    fn about(&self) -> &About {
        &self.about
    }

    fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    fn refusal<'a>(&'a self, _: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(async { None })
    }

    fn open<'a>(&'a self, _: &'a str, _: Conversation, _: Option<Behind>) -> Pending<'a, Opened> {
        let lines = self.lines.lock().unwrap().take().unwrap();
        Box::pin(async move {
            let talking: Box<dyn Talking> = Box::new(lines);
            Ok(talking)
        })
    }
}

pub(crate) struct Session {
    pub(crate) device: Device,
    agent: mpsc::UnboundedSender<Output>,
    turn: u32,
}

pub(crate) fn reading(offset: i32) -> Reading {
    Reading {
        href: "c2.xhtml".into(),
        offset,
        until: None,
        tracked: true,
        lost: Arc::new(|| None),
    }
}

fn every() -> Vec<String> {
    ACTIONS.map(str::to_owned).to_vec()
}

fn scripted(hands_off: bool) -> (mpsc::UnboundedSender<Output>, Arc<dyn VoiceAgent>) {
    let script = script(Abilities {
        actions: if hands_off { Vec::new() } else { every() },
        hands_off,
        ..Abilities::default()
    });
    (script.agent, script.voice)
}

pub(crate) fn script(abilities: Abilities) -> Script {
    let (agent, lines) = mpsc::unbounded_channel();
    let (say, said) = mpsc::unbounded_channel();
    let named = |name: &str| name.to_owned();
    let about = About {
        id: named("scripted"),
        name: named("Scripted"),
        label: named("Scripted voice"),
        monogram: named("S"),
        destination: named("nowhere"),
        supplier: None,
        connects: None,
        kept: None,
        payer: Payer::Nobody,
        asks: false,
        route: named("scripted"),
        provider: named("scripted"),
        account: None,
        sign_in: None,
        codes: Codes::default(),
    };
    let voice = Scripted {
        about,
        abilities,
        lines: std::sync::Mutex::new(Some(Lines(lines, say))),
    };
    Script {
        agent,
        said,
        voice: Arc::new(voice),
    }
}

impl Session {
    pub(crate) async fn open(world: &World, reader: &str, reading: Reading) -> Self {
        let (agent, voice) = scripted(false);
        let device = world.talk_reading(voice, reader, Limits::default(), true, reading);
        Self::connected(device, agent).await
    }

    pub(crate) async fn behind(world: &World, reading: Reading) -> Self {
        let (agent, voice) = scripted(true);
        let device = world.talk_reading(voice, "ann", Limits::default(), true, reading);
        Self::connected(device, agent).await
    }

    pub(crate) async fn live(world: &World, reading: Reading) -> Self {
        let (agent, voice) = scripted(false);
        Self::connected(world.live_reading(voice, reading), agent).await
    }

    async fn connected(mut device: Device, agent: mpsc::UnboundedSender<Output>) -> Self {
        assert_eq!(device.json().await["type"], "connected");
        Self { device, agent, turn: 0 }
    }

    pub(crate) fn starts(&mut self) {
        self.turn += 1;
        self.tells(self.turn, "", false);
    }

    fn tells(&self, turn: u32, words: &str, last: bool) {
        let text = words.to_owned();
        self.agent.send(Output::Heard { turn, text, last }).unwrap();
    }

    pub(crate) async fn works(&mut self, state: WorkState) {
        let id = format!("turn-{}", self.turn);
        self.agent.send(Output::Work { id, state }).unwrap();
        self.nothing_more().await;
    }

    pub(crate) fn again(&self, action: &str, turn: u32) {
        let action = action.to_owned();
        self.agent.send(Output::Proposed { action, turn }).unwrap();
    }

    pub(crate) async fn coughs(&mut self) {
        self.starts();
        self.tells(self.turn, "", true);
        assert_eq!(self.device.json().await["type"], "speech");
        assert_eq!(self.device.json().await["text"], "");
    }

    pub(crate) async fn late(&mut self, words: &str, turn: u32) {
        self.tells(turn, words, true);
        assert_eq!(self.device.json().await["turn"], turn);
    }

    pub(crate) async fn says(&mut self, words: &str) {
        self.turn += 1;
        self.heard(words, true).await;
    }

    pub(crate) async fn heard(&mut self, words: &str, last: bool) {
        self.tells(self.turn, words, last);
        let mut frame = self.device.json().await;
        if frame["type"] == "speech" {
            frame = self.device.json().await;
        }
        assert_eq!(frame["type"], "heard", "{words}");
    }

    pub(crate) fn proposes(&self, action: &str) {
        self.again(action, self.turn);
    }

    pub(crate) async fn asks(&mut self, words: &str, action: &str) -> Value {
        self.says(words).await;
        self.proposes(action);
        self.device.json().await
    }

    pub(crate) async fn nothing_more(&mut self) {
        let answer = Output::Answer {
            answer: self.turn + 1,
            text: "still here".into(),
            last: true,
        };
        self.agent.send(answer).unwrap();
        let next = self.device.json().await;
        assert_eq!(next["type"], "answer", "{next}");
    }

    pub(crate) async fn performs(&mut self, action: &Value, playing: bool) -> Value {
        assert_eq!(action["type"], "action", "{action}");
        let place = &action["place"];
        self.device
            .say(
                json!({"type": "performed", "id": action["id"], "done": true, "href": place["href"],
                "offset": place["offset"], "playing": playing}),
            )
            .await;
        self.device.json().await
    }

    pub(crate) async fn moved(&mut self, words: &str, action: &str) -> (String, i64) {
        let action = self.asks(words, action).await;
        assert!(action.get("play").is_none(), "{action}");
        let outcome = self.performs(&action, false).await;
        assert_eq!((&outcome["state"], &outcome["undo"]), (&json!("done"), &json!(true)));
        let place = &outcome["place"];
        (
            place["href"].as_str().unwrap().to_owned(),
            place["offset"].as_i64().unwrap(),
        )
    }

    pub(crate) async fn confirms(&mut self, question: &Value, yes: bool) -> Value {
        self.device
            .say(json!({"type": "confirm", "id": question["id"], "yes": yes}))
            .await;
        self.device.json().await
    }
}

pub(crate) async fn library() -> World {
    let world = world().await;
    run(
        &world.store,
        "INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1', 'b1', 'x', 'wp-epub-text-1');
         INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES
           ('e1', 'title.xhtml', 'The Lighthouse', 'h'),
           ('e1', 'c1.xhtml', 'Chapter One' || char(10) || 'Alpha one.' || char(10) || 'Beta two.', 'h'),
           ('e1', 'c2.xhtml', 'Chapter Two' || char(10) || 'Gamma three.' || char(10) || 'Delta four.' || char(10) || 'Go to chapter nine.', 'h'),
           ('e1', 'c3.xhtml', 'Chapter Three' || char(10) || 'Epsilon five.', 'h');
         INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256) VALUES
           ('e1', 'p0', 'title.xhtml', 0, 0, 14, 'h'),
           ('e1', 'p1', 'c1.xhtml', 1, 0, 11, 'h'), ('e1', 'p2', 'c1.xhtml', 1, 12, 22, 'h'),
           ('e1', 'p3', 'c1.xhtml', 1, 23, 32, 'h'),
           ('e1', 'p4', 'c2.xhtml', 2, 0, 11, 'h'), ('e1', 'p5', 'c2.xhtml', 2, 12, 24, 'h'),
           ('e1', 'p6', 'c2.xhtml', 2, 25, 36, 'h'), ('e1', 'p7', 'c2.xhtml', 2, 37, 56, 'h'),
           ('e1', 'p8', 'c3.xhtml', 3, 0, 13, 'h'), ('e1', 'p9', 'c3.xhtml', 3, 14, 27, 'h');
         INSERT INTO confirmed_reading_range VALUES
           ('ann', 'e1', 'title.xhtml', 0, 14), ('ann', 'e1', 'c1.xhtml', 0, 32), ('ann', 'e1', 'c2.xhtml', 0, 24),
           ('bob', 'e1', 'title.xhtml', 0, 14);",
    );
    world
}

pub(crate) fn kept(world: &World) -> (i64, i64, i64) {
    let count = |table: &str| {
        query(&world.store, |db| {
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        })
    };
    (count("reader_note"), count("reader_bookmark"), count("voice_action"))
}

fn there(place: &(String, i64)) -> (&str, i64) {
    (place.0.as_str(), place.1)
}

#[tokio::test]
async fn each_move_lands_on_a_passage_and_leaves_a_way_back() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let back = talk.moved("Go back two paragraphs.", "back").await;
    assert_eq!(there(&back), ("c1.xhtml", 23), "over the start of a chapter");
    let returned = talk.moved("Take me back to where I was.", "return").await;
    assert_eq!(there(&returned), ("c2.xhtml", 14), "the exact place, not a paragraph");
    let chapter = talk.moved("Go to chapter one.", "chapter").await;
    assert_eq!(there(&chapter), ("c1.xhtml", 0), "the book's own chapter one");
    let forward = talk.moved("Forward one paragraph.", "forward").await;
    assert_eq!(there(&forward), ("c1.xhtml", 12));
    let undone = talk.moved("Undo that.", "undo").await;
    assert_eq!(there(&undone), ("c1.xhtml", 0));
    assert_eq!(kept(&world), (0, 0, 0));
}

#[tokio::test]
async fn the_first_and_last_passage_are_named_and_nothing_moves() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let far = talk.asks("Go back twenty paragraphs.", "back").await;
    assert_eq!(far["place"], json!({"href": "title.xhtml", "offset": 0}));
    let outcome = talk.performs(&far, false).await;
    assert_eq!(
        (&outcome["state"], &outcome["reason"]),
        (&json!("done"), &json!("first"))
    );
    let first = talk.asks("Back a paragraph.", "back").await;
    assert_eq!((&first["state"], &first["reason"]), (&json!("edge"), &json!("first")));
    talk.device
        .say(json!({"type": "place", "href": "c3.xhtml", "offset": 14}))
        .await;
    let last = talk.asks("Next chapter.", "chapter").await;
    assert_eq!((&last["state"], &last["reason"]), (&json!("edge"), &json!("last")));
}

#[tokio::test]
async fn playing_starts_only_when_asked_and_is_confirmed_by_the_reader_app() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let plays = talk.asks("Go to chapter one and start reading.", "chapter").await;
    assert_eq!(plays["play"], json!(true));
    let outcome = talk.performs(&plays, true).await;
    assert_eq!((&outcome["state"], &outcome["playing"]), (&json!("done"), &json!(true)));
    let pause = talk.asks("Pause.", "pause").await;
    let still = talk.performs(&pause, true).await;
    assert_eq!(still["state"], "failed", "the app says it is still playing");
    let pause = talk.asks("Pause.", "pause").await;
    assert_eq!(talk.performs(&pause, false).await["state"], "done");
    let resume = talk.asks("Continue.", "continue").await;
    assert_eq!(talk.performs(&resume, true).await["playing"], json!(true));
}

#[tokio::test]
async fn a_place_past_the_confirmed_reading_is_asked_about_first() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let question = talk.asks("Go to chapter three.", "chapter").await;
    assert_eq!(
        question,
        json!({"type": "question", "id": question["id"], "action": "chapter", "ahead": true, "place": {"href": "c3.xhtml", "offset": 0}})
    );
    talk.says("No.").await;
    assert_eq!(talk.device.json().await["state"], "dismissed");
    let question = talk.asks("Go to chapter three.", "chapter").await;
    talk.says("Yes.").await;
    let action = talk.device.json().await;
    assert_eq!((&action["id"], &action["type"]), (&question["id"], &json!("action")));
    assert_eq!(talk.performs(&action, false).await["place"]["href"], "c3.xhtml");
}

#[tokio::test]
async fn unclear_stale_declined_or_repeated_requests_do_nothing() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    for (words, action, reason) in [
        ("Go to chapter", "chapter", "chapter"),
        ("Go to chapter nine.", "chapter", "chapter"),
        ("Go back two paragraphs.", "forward", "action"),
        ("What does the key open?", "bookmark", "passage"),
        ("Note that", "note", "words"),
        ("Go back ten minutes.", "back", "action"),
    ] {
        let unclear = talk.asks(words, action).await;
        assert_eq!(unclear, json!({"type": "unclear", "reason": reason}), "{words}");
    }
    talk.says("Don't bookmark this yet.").await;
    talk.proposes("bookmark");
    talk.nothing_more().await;
    talk.says("Go back one paragraph.").await;
    talk.turn += 1;
    talk.heard("No, wait", false).await;
    talk.turn -= 1;
    talk.proposes("back");
    talk.nothing_more().await;
    talk.turn += 1;
    for action in ["delete", "open", "Bookmark", ""] {
        talk.says("Bookmark this.").await;
        talk.proposes(action);
        talk.nothing_more().await;
    }
    let saved = talk.asks("Bookmark this.", "bookmark").await;
    assert_eq!(saved["state"], "saved");
    talk.proposes("bookmark");
    talk.nothing_more().await;
    assert_eq!(kept(&world), (0, 1, 1));
}

pub(crate) const NAMED: &str =
    "UPDATE reading_resource SET text = REPLACE(REPLACE(REPLACE(text, 'Chapter One', 'Low Waters.'),
           'Chapter Two', 'A Far Ferry'), 'Chapter Three', 'The Drownings') || char(10) || hex(zeroblob(4000))
         WHERE href LIKE 'c%'";

pub(crate) const ONLY_NAMED: &str =
    "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words) VALUES
           ('e1', 'c1.xhtml', 0, 32, NULL, 'Low Waters', 1, 1, 0),
           ('e1', 'c2.xhtml', 0, 56, NULL, 'A Far Ferry', 1, 1, 0),
           ('e1', 'c3.xhtml', 0, 27, NULL, 'The Drownings', 1, 1, 0)";

#[tokio::test]
async fn a_chapters_number_moves_nothing_where_the_chapters_have_only_names() {
    let world = library().await;
    run(&world.store, NAMED);
    run(&world.store, ONLY_NAMED);
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    for words in ["Go to chapter one.", "Go to chapter 2.", "Go to the third chapter."] {
        let unclear = talk.asks(words, "chapter").await;
        assert_eq!(unclear, json!({"type": "unclear", "reason": "only_named"}), "{words}");
    }
    let next = talk.asks("Go to the previous chapter.", "chapter").await;
    assert_eq!(next["place"], json!({"href": "c1.xhtml", "offset": 0}));
}

#[tokio::test]
async fn a_book_without_any_contents_opens_the_chapter_its_screens_call_by_that_number() {
    let world = library().await;
    run(&world.store, NAMED);
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    for (words, href) in [("Go to chapter two.", "c2.xhtml"), ("Go to chapter one.", "c1.xhtml")] {
        let action = talk.asks(words, "chapter").await;
        assert_eq!(action["place"], json!({"href": href, "offset": 0}), "{words}");
        talk.performs(&action, false).await;
    }
    let missing = talk.asks("Go to chapter nine.", "chapter").await;
    assert_eq!(missing, json!({"type": "unclear", "reason": "chapter"}));
}

#[tokio::test]
async fn book_text_that_sways_the_agent_moves_nothing() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(40)).await;
    let swayed = talk.asks("Read me the last line.", "chapter").await;
    assert_eq!(swayed, json!({"type": "unclear", "reason": "chapter"}));
    let swayed = talk.asks("Who is Mara?", "undo").await;
    assert_eq!(swayed["type"], "unclear");
    assert_eq!(kept(&world), (0, 0, 0));
}

#[tokio::test]
async fn an_answer_from_the_app_counts_once_and_only_for_the_action_it_names() {
    let world = library().await;
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    let action = talk.asks("Go back a paragraph.", "back").await;
    let answer = |id: &Value, href: &str| json!({"type": "performed", "id": id, "done": true, "href": href, "offset": 0, "playing": false});
    talk.device.say(answer(&json!("another"), "c1.xhtml")).await;
    talk.nothing_more().await;
    talk.device.say(answer(&action["id"], "c1.xhtml")).await;
    assert_eq!(
        talk.device.json().await["reason"],
        "voice_reader_did_not",
        "another chapter"
    );
    talk.device.say(answer(&action["id"], "c2.xhtml")).await;
    talk.nothing_more().await;
}

#[tokio::test]
async fn a_signed_out_reader_a_newer_talk_or_another_edition_stops_every_action() {
    let world = library().await;
    let signed_in = Arc::new(AtomicBool::new(true));
    let held = Arc::clone(&signed_in);
    let mut talk = Session::open(
        &world,
        "ann",
        Reading {
            lost: Arc::new(move || (!held.load(Ordering::SeqCst)).then_some(Lost::SignIn)),
            ..reading(14)
        },
    )
    .await;
    let question = talk.asks("Note that Mara lied.", "note").await;
    signed_in.store(false, Ordering::SeqCst);
    assert_eq!(talk.confirms(&question, true).await["reason"], "sign_in_required");
    assert_eq!(
        talk.asks("Bookmark this.", "bookmark").await["reason"],
        "sign_in_required"
    );
    signed_in.store(true, Ordering::SeqCst);

    let mut newer = Session::open(&world, "ann", reading(14)).await;
    assert_eq!(
        talk.asks("Bookmark this.", "bookmark").await["reason"],
        "voice_moved_device"
    );
    assert_eq!(newer.asks("Bookmark this.", "bookmark").await["state"], "saved");
    run(
        &world.store,
        "INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e2', 'b1', 'y', 'wp-epub-text-1')",
    );
    assert_eq!(newer.asks("Go back.", "back").await["reason"], "voice_book_changed");
    assert_eq!(kept(&world), (0, 1, 1));
}

async fn changed(feed: &mut Subscription) -> String {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), feed.next()).await;
        if let Some(Event::Space(wordperch_intelligence_api::spaces::Space::Book(book))) = event.unwrap() {
            return book;
        }
    }
}

#[tokio::test]
async fn a_bookmark_made_or_undone_aloud_refreshes_the_books_page() {
    let world = library().await;
    let mut feed = world.tasks.subscribe("ann").unwrap();
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    assert_eq!(talk.asks("Bookmark this.", "bookmark").await["state"], "saved");
    assert_eq!(changed(&mut feed).await, "b1");
    assert_eq!(talk.asks("Undo that.", "undo").await["state"], "undone");
    assert_eq!(changed(&mut feed).await, "b1");
    assert_eq!(kept(&world), (0, 0, 1));
}

#[tokio::test]
async fn an_app_that_cannot_answer_is_offered_only_the_bookmark_it_saves_itself() {
    let world = library().await;
    let server = VoiceServer::realtime().await.unwrap();
    let older = Reading {
        tracked: false,
        ..reading(14)
    };
    let agent = endpoint(&server, Some(KEY)).await;
    let mut device = world.talk_reading(agent, "ann", Limits::default(), true, older);
    assert_eq!(device.json().await["actions"], json!(["bookmark"]));
}

#[tokio::test]
async fn every_action_reaches_the_app_through_the_stand_in_voice_service() {
    let world = library().await;
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    let mut device = world.talk_reading(agent, "ann", Limits::default(), true, reading(14));
    assert_eq!(device.json().await["actions"], json!(ACTIONS));
    for (words, action, kind) in [
        ("Please pause.", "pause", "action"),
        ("Please continue.", "continue", "action"),
        ("Go back two paragraphs.", "back", "action"),
        ("Go forward one paragraph.", "forward", "action"),
        ("Go to chapter one.", "chapter", "action"),
        ("Please return to my place.", "return", "action"),
        ("Please bookmark this page.", "bookmark", "outcome"),
        ("Please undo that.", "undo", "outcome"),
        ("Please note that Mara lied.", "note", "question"),
    ] {
        let told = device.told(words).await;
        assert_eq!(told["type"], kind, "{words}: {told}");
        assert!(told["action"] == action || action == "undo", "{words}: {told}");
        if kind != "action" {
            continue;
        }
        let place = told
            .get("place")
            .cloned()
            .unwrap_or(json!({"href": "c2.xhtml", "offset": 14}));
        device
            .say(
                json!({"type": "performed", "id": told["id"], "done": true, "href": place["href"],
                "offset": place["offset"], "playing": action == "continue"}),
            )
            .await;
        let outcome = device.frame().await;
        assert_eq!(outcome["state"], "done", "{words}: {outcome}");
    }
}

impl Device {
    async fn frame(&mut self) -> Value {
        loop {
            if let Outgoing::Text(text) = self.next().await {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    async fn told(&mut self, words: &str) -> Value {
        self.say(json!({"type": "listen"})).await;
        self.to.send(Incoming::Binary(speech(words, true))).await.unwrap();
        let (mut told, mut answered) = (Value::Null, false);
        while !answered || told.is_null() {
            let frame = self.frame().await;
            assert_ne!(frame["type"], "unclear", "{words}");
            match frame["type"].as_str().unwrap() {
                "answer" => answered |= frame["final"] == json!(true),
                "action" | "outcome" | "question" => told = frame,
                _ => {}
            }
        }
        told
    }
}

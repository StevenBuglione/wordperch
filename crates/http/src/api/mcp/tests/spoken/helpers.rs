use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use axum::http::Method;
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::voice::session::Question;
use wordperch_providers_api::task::Aloud;
use wordperch_voice_api::{LiveTool, LiveTools, Said, Unmet};

use super::*;
use crate::api::ai::space::tests::helpers::{ASKS, DAY, TOOLS, ask, keep, kept, key, path, stocked, words};
use crate::api::ai::space::tests::script::{Step, say};
use crate::api::ai::space::tests::world::{ANN, World as Space};
use crate::api::voice::chat::Picks;
use crate::api::voice::helper::{About, helper};

const ALWAYS_THERE: [&str; 1] = ["search_library"];

pub(super) fn seen(api: &Api<Tested>, asked: Option<&voice::Open>) -> bool {
    let store = api.store().ok().unwrap();
    asked.is_some_and(|asked| shows_cards::<Tested>(&store, "r1", asked))
}

fn begun() -> Space {
    let world = stocked();
    world.read(ANN, "e1", "one", 900);
    world
}

async fn talking(world: Space, cards: bool) -> Spoken<Space> {
    let mut asked = json!({"type": "open", "bookId": LANTERN, "numbered": true, "live": true, "saves": true});
    asked["cards"] = json!(cards);
    let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
        panic!("opens")
    };
    Spoken::open(world, Some(LANTERN), Some(asked)).await
}

impl Spoken<Space> {
    async fn turns(&mut self, said: &str) {
        self.reader_says(said).await;
        self.agent(WorkState::Started).await;
    }

    async fn rests(&mut self, said: &str) {
        self.agent(WorkState::Finished).await;
        self.answers(said, true);
        self.until("answer").await;
        let heard = json!({"type": "played", "answer": self.turn, "at": said.len()});
        self.app(heard).await;
    }

    async fn suggests(&self, helper: &Value) -> Value {
        let listed = self.calls("list_helpers", &json!({})).await.unwrap();
        assert_eq!(listed["isError"], false, "{listed}");
        let changes = json!([{"place": DAY, "value": "saturday"}]);
        let asked = json!({"helper": key(helper), "changes": changes});
        let told = self.calls("change_helper", &asked).await.unwrap();
        told["structuredContent"].clone()
    }

    async fn offers(&self) -> bool {
        let names = self.names().await;
        let offers = |tool: &str| names.iter().any(|name| name == tool);
        assert!(ALWAYS_THERE.into_iter().all(offers), "{names:?}");
        let there = TOOLS.map(offers);
        assert!(there == [true; 3] || there == [false; 3], "{names:?}");
        there == [true; 3]
    }
}

#[tokio::test]
async fn a_change_asked_for_aloud_waits_on_the_screen_and_then_in_the_chat() {
    let world = begun();
    let helper = kept(&world, 1).await;
    let mut spoken = talking(world, true).await;
    assert!(spoken.offers().await);
    assert!(spoken.talk.instructions.contains("helpers"), "the voice hands it over");

    spoken.turns(ASKS).await;
    let told = spoken.suggests(&helper).await;
    assert_eq!(told["kept"], false, "{told}");
    let shown = spoken.until("card").await.pop().unwrap();
    let card = &shown["card"];
    assert_eq!(
        (&card["type"], &card["kind"]),
        (&json!("card"), &json!("helper-change"))
    );
    assert!(words(&card["data"]["now"]).contains("Sunday"), "{card}");
    assert!(words(&card["data"]["then"]).contains("Saturday"), "{card}");
    serde_json::from_value::<wordperch_contract::types::VoiceServerMessage>(shown.clone()).unwrap();
    spoken.rests("It would come on Saturdays instead.").await;

    spoken.turns("Yes, keep it.").await;
    let own = path(&helper);
    let still = spoken.world.get(ANN, &own).await;
    assert_eq!(still["fingerprint"], card["data"]["from"], "a yes changes nothing");
    spoken.rests("Press Keep and it is done.").await;
    let (status, page) = ask(&spoken.world, Method::PATCH, &own, &keep(&card["data"])).await;
    assert_eq!((status, &page["fingerprint"]), (200, &card["data"]["to"]), "{page}");

    let world = spoken.ends().await;
    let threads = "SELECT id FROM ai_thread";
    let thread: String = world.db.query_row(threads, [], |row| row.get(0)).unwrap();
    let chat = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    let messages = chat["messages"].as_array().unwrap().iter();
    let saved: Vec<(&Value, &Value)> = messages
        .flat_map(|message| {
            let parts = message["parts"].as_array().unwrap();
            let last = parts.last().unwrap();
            parts.iter().map(move |part| (part, last))
        })
        .filter(|(part, _)| part["type"] == "card")
        .collect();
    assert_eq!(saved, [(card, card)], "once, under the answer: {chat}");
}

#[tokio::test]
async fn only_what_the_reader_says_aloud_asks_for_a_change() {
    let world = begun();
    let helper = kept(&world, 1).await;
    let mut spoken = talking(world, true).await;
    for said in ["Who is Mara?", "What does my Sunday helper do?", "Leave it on Sunday."] {
        spoken.turns(said).await;
        let told = spoken.suggests(&helper).await;
        assert_eq!(told["error"], "helper_not_asked", "{said}");
        spoken.rests("All right.").await;
    }
    spoken.turns(ASKS).await;
    spoken.rests("Saturday morning, or Saturday evening?").await;
    spoken.turns("The first one.").await;
    let told = spoken.suggests(&helper).await;
    assert_eq!(told["kept"], false, "an answer to the agent's own question: {told}");
    spoken.until("card").await;
}

#[tokio::test]
async fn a_talk_offers_the_helpers_only_where_a_card_can_be_seen() {
    let world = begun();
    let without = talking(world, true).await;
    assert!(!without.offers().await, "none yet");
    let world = without.ends().await;
    kept(&world, 1).await;
    let blind = talking(world, false).await;
    assert!(!blind.offers().await, "an app that can't draw the card");
    assert!(!blind.talk.instructions.contains("helpers"));
    let world = blind.ends().await;
    let seeing = talking(world, true).await;
    assert!(seeing.offers().await);
    let world = seeing.ends().await;
    let off = "INSERT INTO helper_server(id,off) VALUES(1,1) ON CONFLICT DO UPDATE SET off=1";
    world.db.execute(off, []).unwrap();
    assert!(!talking(world, true).await.offers().await, "turned off");
}

#[derive(Debug, Default)]
struct Screen {
    said: &'static str,
    cards: Mutex<Vec<Value>>,
}

impl LiveTools for Screen {
    fn offered(&self) -> Vec<LiveTool> {
        Vec::new()
    }

    fn call(&self, name: &str, _: &str) -> Result<String, Unmet> {
        panic!("{name} is no tool of this talk")
    }

    fn opened(&self, _: i64) {}

    fn cards(&self) -> bool {
        true
    }

    fn card(&self, card: &str) {
        self.cards.lock().unwrap().push(serde_json::from_str(card).unwrap());
    }

    fn said(&self) -> Pending<'static, Said> {
        let now = self.said.to_owned();
        Box::pin(async { Said { now, ..Said::default() } })
    }
}

#[tokio::test]
async fn the_agent_an_owners_voice_asks_suggests_a_change_from_what_the_reader_said() {
    let world = begun();
    let own = kept(&world, 1).await;
    let about = About {
        book: Some(LANTERN.into()),
        thread: Some(world.chat(ANN).await),
        saves: true,
    };
    let picks = Picks {
        recent: vec![ModelChoice::account("account:small")],
        ..Picks::default()
    };
    let desk = Box::pin(helper(&world.api, &"A".repeat(43).into(), about, picks, &[]))
        .await
        .unwrap();
    for (said, cards) in [("Who is Mara?", 0), (ASKS, 1)] {
        let screen = Arc::new(Screen {
            said,
            ..Screen::default()
        });
        let tools: Arc<dyn LiveTools> = Arc::<Screen>::clone(&screen);
        let change = json!({"helper": key(&own), "changes": [{"place": DAY, "value": "saturday"}]});
        world.script.steps.lock().unwrap().extend([
            Step::Call("list_helpers", json!({})),
            Step::Call("change_helper", change),
            say(&["All right."]),
        ]);
        let answer = desk.ask(Question {
            id: wordperch_store::uuid().unwrap(),
            text: ASKS.to_owned(),
            aloud: Aloud {
                guide: "Answer aloud.".into(),
                tools,
            },
            over: Arc::new(AtomicBool::new(false)),
        });
        assert_eq!(answer.await, Ok("All right.".to_owned()));
        let asked = world.script.asked.lock().unwrap().last().cloned().unwrap();
        assert!(TOOLS.iter().all(|tool| asked.names.iter().any(|name| name == tool)));
        let shown = screen.cards.lock().unwrap();
        assert_eq!(shown.len(), cards, "{said}: {shown:?}");
        assert!(shown.iter().all(|card| card["kind"] == "helper-change"));
    }
}

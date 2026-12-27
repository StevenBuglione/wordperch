use std::sync::atomic::AtomicBool;

use wordperch_harness_api::{EarlierMessage, Speaker};
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::voice::session::Question;
use wordperch_providers_api::task::Aloud;
use wordperch_voice_api::{Asked, LiveTool, LiveTools, Unmet};

use super::*;
use crate::api::ai::space::tests::script::{Step, say};
use crate::api::ai::space::tests::world::{ANN, World as Space, text_of};
use crate::api::voice::chat::Picks;
use crate::api::voice::helper::{About as Asking, helper};

const THEORY: &str = "Suspects Mara hid the lantern herself.";
const SAID: &str = "I think Mara hid the lantern herself. Remember that.";
const CHAT_TOOLS: [&str; 5] = ["list_chats", "search_chats", "read_chat", "remember", "forget"];

impl Stage for Space {
    fn api(&self) -> &Arc<Api<Tested>> {
        &self.api
    }

    fn db(&self) -> &rusqlite::Connection {
        &self.db
    }
}

fn library() -> Space {
    let world = Space::new();
    world.read(ANN, "e1", "one", 900);
    world
}

fn keeps() -> Value {
    json!({"text": THEORY, "kind": "view"})
}

async fn known(world: &Space) -> Vec<Value> {
    world.space(ANN).await["known"].as_array().unwrap().clone()
}

impl<W: Stage> Spoken<W> {
    pub(super) async fn names(&self) -> Vec<String> {
        let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}).to_string();
        let bearer = format!("Bearer {}", self.token);
        let (_, body) = Box::pin(turn_answer(self.world.api(), &bearer, list.as_bytes())).await;
        let listed: Value = serde_json::from_str(&body.unwrap()).unwrap();
        let tools = listed["result"]["tools"].as_array().unwrap().iter();
        tools.map(|tool| tool["name"].as_str().unwrap().to_owned()).collect()
    }

    pub(super) async fn ends(mut self) -> W {
        self.app(json!({"type": "end"})).await;
        self.until("ended").await;
        self.world
    }
}

#[tokio::test]
async fn what_the_reader_asks_aloud_to_remember_is_on_the_books_page_until_they_ask_to_forget_it() {
    let mut spoken = Spoken::saving(library(), None).await;
    let names = spoken.names().await;
    assert!(
        CHAT_TOOLS.iter().all(|tool| names.iter().any(|name| name == tool)),
        "{names:?}"
    );

    spoken.reader_says(SAID).await;
    spoken.agent(WorkState::Started).await;
    let page = spoken.world.follow(ANN);
    let kept = spoken.calls("remember", &keeps()).await.unwrap();
    assert_eq!(
        (&kept["isError"], &kept["structuredContent"]["key"]),
        (&json!(false), &json!("k1")),
        "{kept}"
    );
    let told = page.await;
    assert!(
        told.iter()
            .any(|event| event["type"] == "space" && event["book"] == LANTERN),
        "an open page hears of it: {told:?}"
    );
    let items = known(&spoken.world).await;
    assert_eq!((items.len(), &items[0]["text"]), (1, &json!(THEORY)));
    let source = &items[0]["sources"][0];
    let thread = source["thread"].as_str().unwrap().to_owned();
    let chat = spoken.world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    assert_eq!(chat["messages"][0]["id"], source["message"]);
    assert_eq!(text_of(&chat["messages"][0]), SAID);
    spoken.answers("I'll remember that you suspect Mara.", true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 36})).await;

    spoken.reader_says("Don't forget it, will you?").await;
    let unasked = spoken.calls("forget", &json!({"item": "k1"})).await.unwrap();
    assert_eq!(unasked["structuredContent"]["error"], "memory_not_asked");
    spoken.answers("I won't.", true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 2, "at": 8})).await;

    spoken.reader_says("Actually, please forget that.").await;
    let page = spoken.world.follow(ANN);
    let gone = spoken.calls("forget", &json!({"item": "k1"})).await.unwrap();
    assert_eq!(gone["structuredContent"]["forgotten"], THEORY, "{gone}");
    assert!(page.await.iter().any(|event| event["type"] == "space"));
    assert_eq!(known(&spoken.world).await, Vec::<Value>::new());
    spoken.answers("It's forgotten: no more about Mara hiding it.", true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 3, "at": 45})).await;
    let again = spoken.calls("remember", &keeps()).await.unwrap();
    assert_eq!(again["isError"], true, "{again}");

    let world = spoken.ends().await;
    let next = Spoken::saving(world, Some(&thread)).await;
    let earlier: Vec<&str> = next.talk.earlier.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(
        earlier,
        [
            "Don't forget it, will you?",
            "[Used Forgetting what you asked: You didn't ask to forget anything]\n\nI won't."
        ],
        "like a typed chat, the next voice hears what was looked up"
    );
    assert!(!next.talk.work.contains("Suspects"));

    let world = next.ends().await;
    for thread in [thread, world.chat(ANN).await] {
        world
            .ask(ANN, &thread, "Who has it now?", vec![say(&["Nobody yet."])])
            .await;
        let asked = world.script.asked.lock().unwrap().last().cloned().unwrap();
        let heard = format!("{:?} {:?}", asked.known, asked.earlier);
        assert!(!heard.contains("Suspects") && !heard.contains("hid"), "{heard}");
    }
}

#[tokio::test]
async fn a_later_talk_knows_what_was_kept_and_can_forget_it() {
    let world = library();
    let chat = world.chat(ANN).await;
    let steps = vec![Step::Call("remember", keeps()), say(&["It could be."])];
    world.ask(ANN, &chat, "Could it have been Mara?", steps).await;

    let mut spoken = Spoken::saving(world, None).await;
    assert!(
        spoken.talk.work.contains(&format!("k1 (view): \"{THEORY}\"")),
        "{}",
        spoken.talk.work
    );
    spoken.reader_says("Forget what I said about Mara.").await;
    let gone = spoken.calls("forget", &json!({"item": "k1"})).await.unwrap();
    assert_eq!(gone["isError"], false, "{gone}");
    assert_eq!(known(&spoken.world).await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_talk_that_isnt_saved_is_never_offered_what_it_cant_do() {
    let asked = json!({"type": "open", "bookId": LANTERN, "numbered": true, "live": true});
    let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
        panic!("opens")
    };
    let mut spoken = Spoken::open(library(), Some(LANTERN), Some(asked)).await;
    let names = spoken.names().await;
    assert!(
        CHAT_TOOLS.iter().all(|tool| !names.iter().any(|name| name == tool)),
        "{names:?}"
    );
    spoken.reader_says(SAID).await;
    let hidden = spoken.calls("remember", &keeps()).await;
    assert!(hidden.unwrap().is_null(), "it is no tool of this talk");
}

#[derive(Debug)]
pub(super) struct Heard(Asked);

impl LiveTools for Heard {
    fn offered(&self) -> Vec<LiveTool> {
        Vec::new()
    }

    fn call(&self, _: &str, _: &str) -> Result<String, Unmet> {
        Err(Unmet {
            reason: "stopped",
            words: String::new(),
        })
    }

    fn question(&self) -> Pending<'static, Option<Asked>> {
        let asked = self.0.clone();
        Box::pin(async move { Some(asked) })
    }

    fn opened(&self, _: i64) {}
}

pub(super) fn put(world: &Space, thread: &str, id: &str, text: &str) -> Arc<Heard> {
    let sql = "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,created_at,seq)
        VALUES(?1,?2,'r1','reader',?3,?4,1,(SELECT coalesce(max(seq),0)+1 FROM ai_message WHERE thread_id=?2))";
    let parts = json!([{"type": "text", "text": text}]).to_string();
    world.db.execute(sql, [id, thread, &parts, text]).unwrap();
    Arc::new(Heard(Asked {
        thread: thread.to_owned(),
        message: id.to_owned(),
    }))
}

#[tokio::test]
async fn the_agent_an_owners_voice_asks_remembers_and_forgets_as_in_a_typed_chat() {
    let world = library();
    let thread = world.chat(ANN).await;
    let about = Asking {
        book: Some(LANTERN.into()),
        thread: Some(thread.clone()),
        saves: true,
    };
    let earlier = [EarlierMessage {
        speaker: Speaker::Reader,
        text: "Hello again.".into(),
    }];
    let picks = Picks {
        recent: vec![ModelChoice::account("account:small")],
        ..Picks::default()
    };
    let desk = Box::pin(helper(&world.api, &"A".repeat(43).into(), about, picks, &earlier))
        .await
        .unwrap();
    let ask = |text: &str, tools: Arc<Heard>, steps: Vec<Step>| {
        world.script.steps.lock().unwrap().extend(steps);
        desk.ask(Question {
            id: wordperch_store::uuid().unwrap(),
            text: text.to_owned(),
            aloud: Aloud {
                guide: "Answer aloud.".into(),
                tools,
            },
            over: Arc::new(AtomicBool::new(false)),
        })
    };
    let last = || world.script.asked.lock().unwrap().last().cloned().unwrap();

    let tools = put(&world, &thread, "q1", SAID);
    let steps = vec![Step::Call("remember", keeps()), say(&["I'll remember that [k1]."])];
    let answer = ask(SAID, tools, steps).await;
    assert_eq!(answer, Ok("I'll remember that.".to_owned()), "no key is ever said");
    assert_eq!(known(&world).await[0]["text"], THEORY);
    let first = last();
    assert_eq!(first.earlier, ["Hello again."]);
    assert!(first.names.iter().any(|name| name == "remember"));
    assert!(
        !first.names.iter().any(|name| name == "write_note"),
        "the voice does that itself"
    );

    let tools = put(&world, &thread, "q2", "Forget it, please.");
    let steps = vec![Step::Call("forget", json!({"item": "k1"})), say(&["Forgotten."])];
    let answer = ask("Forget it, please.", tools, steps).await;
    assert_eq!(answer, Ok("Forgotten.".to_owned()));
    assert_eq!(known(&world).await, Vec::<Value>::new());

    let tools = put(&world, &thread, "q3", "Who has it?");
    let answer = ask("Who has it?", tools, vec![say(&["Nobody."])]).await;
    assert_eq!(answer, Ok("Nobody.".to_owned()));
    let last = last();
    let heard = format!("{:?} {:?}", last.known, last.earlier);
    assert!(!heard.contains("Suspects") && !heard.contains("hid"), "{heard}");
}

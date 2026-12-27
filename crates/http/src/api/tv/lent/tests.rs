use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use super::super::super::ai::space::tests::script::{Step, say};
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, World, cookie_of, text_of};
use super::plans_only;

const ANNS: &str = "00000000-0000-4000-8000-00000000000a";
const BOBS: &str = "00000000-0000-4000-8000-00000000000b";
const OFF: (u16, &str) = (403, "tv_ai_off");
const COSTS: (u16, &str) = (403, "tv_ai_by_use_off");

fn tv(device: &str) -> String {
    let letter = device.chars().last().unwrap().to_ascii_uppercase();
    format!("wordperch-display={}", letter.to_string().repeat(43))
}

fn phone(reader: &str) -> String {
    format!("wordperch-reader={}", cookie_of(reader))
}

fn operation() -> String {
    wordperch_store::uuid().unwrap()
}

fn question(text: &str) -> Value {
    json!({"text": text, "choice": {"account": "account:small"}, "operationId": operation()})
}

fn code(reply: &(u16, Value)) -> (u16, &str) {
    (reply.0, reply.1["code"].as_str().unwrap_or_default())
}

impl World {
    fn sits(&self, reader: &str, device: &str, lent: bool) {
        self.seated(reader, device, i64::from(lent));
    }

    fn seated(&self, reader: &str, device: &str, lent: i64) {
        let token = tv(device).split_once('=').unwrap().1.to_owned();
        self.db
            .execute(
                "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at,own_ai)
                 VALUES(?,?,'Den',?,?,5,?)",
                params![device, reader, verifier(&token).as_slice(), now() + 1_000, lent],
            )
            .unwrap();
    }

    async fn through(&self, who: &str, method: Method, path: &str, body: Option<Value>) -> (u16, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::COOKIE, who)
            .header(header::ORIGIN, "https://books.test")
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        let reply = Box::pin(Arc::clone(&self.api).serve(request)).await.unwrap();
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        let last = bytes.split(|&byte| byte == b'\n').rfind(|line| !line.is_empty());
        let last = last.map_or(Value::Null, |line| serde_json::from_slice(line).unwrap());
        (status, last)
    }

    async fn posts(&self, who: &str, path: &str, body: Value) -> (u16, Value) {
        self.through(who, Method::POST, path, Some(body)).await
    }

    async fn lends(&self, reader: &str, device: &str, on: bool) -> u16 {
        let path = format!("devices/{device}/ai");
        self.through(&phone(reader), Method::PUT, &path, Some(json!({ "on": on })))
            .await
            .0
    }

    async fn chooses(&self, device: &str, wish: Value) -> u16 {
        let path = format!("devices/{device}/ai");
        self.through(&phone(ANN), Method::PUT, &path, Some(wish)).await.0
    }

    async fn asks_paid(&self, device: &str, thread: &str) -> (u16, Value) {
        let path = format!("display/me/ai/threads/{thread}/messages");
        let mut asked = question("Who walked there?");
        asked["choice"] = json!({"account": "account:paid"});
        self.posts(&tv(device), &path, asked).await
    }

    async fn paid_refusal(&self, thread: &str) -> String {
        let before = self.requests();
        let sent = self.asks_paid(ANNS, thread).await;
        assert_eq!(sent.0, 200, "{}", sent.1);
        let answer = self.answered(ANN, thread).await;
        assert_eq!(self.requests(), before, "nothing was spent");
        answer["parts"][0]["code"].as_str().unwrap_or_default().to_owned()
    }

    fn own_ai(&self, device: &str) -> i64 {
        let asked = "SELECT own_ai FROM display_device WHERE id=?";
        self.db.query_row(asked, [device], |row| row.get(0)).unwrap()
    }

    async fn starts(&self, device: &str) -> String {
        let made = self
            .posts(
                &tv(device),
                "display/me/ai/threads",
                json!({"mode": "ask", "book": BOOK}),
            )
            .await;
        assert_eq!(made.0, 200, "{}", made.1);
        made.1["id"].as_str().unwrap().to_owned()
    }

    async fn asks_on(&self, device: &str, thread: &str, text: &str) -> (u16, Value) {
        let path = format!("display/me/ai/threads/{thread}/messages");
        self.posts(&tv(device), &path, question(text)).await
    }
}

#[test]
fn the_switch_starts_on_only_with_an_account_and_never_beside_a_key() {
    assert!(!plans_only(&[]));
    assert!(plans_only(&["paste_code"]));
    assert!(plans_only(&["device_code", "paste_code"]));
    assert!(!plans_only(&["api_key"]));
    assert!(!plans_only(&["paste_code", "api_key"]));
}

#[tokio::test]
async fn a_tv_that_may_use_the_account_gets_its_answer() {
    let world = World::new();
    world.sits(ANN, ANNS, true);
    let thread = world.starts(ANNS).await;
    world.script.steps.lock().unwrap().push_back(say(&["Mara did."]));
    let sent = world.asks_on(ANNS, &thread, "Who walked past the stones?").await;
    assert_eq!(sent.0, 200, "{}", sent.1);
    assert_eq!(text_of(&world.answered(ANN, &thread).await), "Mara did.");
    assert_eq!(world.requests(), 1);
}

#[tokio::test]
async fn a_tv_that_may_not_use_the_account_is_refused_everywhere_and_sends_nothing() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    world.sits(ANN, ANNS, false);
    let thread = world.chat(ANN).await;
    let ask = json!({"question": "Who is Mara?", "choice": "account:small"});
    let study = json!({"mode": "recap", "choice": "account:small"});
    let doors = [
        ("display/me/ai/threads".to_owned(), json!({"mode": "ask", "book": BOOK})),
        ("display/me/ai/threads".to_owned(), json!({"mode": "ask"})),
        (
            format!("display/me/ai/threads/{thread}/messages"),
            question("Who is Mara?"),
        ),
        (format!("display/books/{BOOK}/ask"), ask),
        (
            format!("display/books/{BOOK}/catch-up"),
            json!({"operationId": operation()}),
        ),
        (format!("display/books/{BOOK}/study"), study),
    ];
    for (path, body) in doors {
        let refused = world.posts(&tv(ANNS), &path, body).await;
        assert_eq!(code(&refused), OFF, "{path}: {}", refused.1);
    }
    assert_eq!(world.requests(), 0);
    let list = world
        .through(&tv(ANNS), Method::GET, "display/me/ai/threads", None)
        .await;
    assert_eq!(list.0, 200, "her chats can still be read there");
    let answer = world.ask(ANN, &thread, "Who is Mara?", vec![say(&["A walker."])]).await;
    assert_eq!(text_of(&answer), "A walker.", "her phone still asks");
}

#[tokio::test]
async fn a_chat_of_a_project_is_named_and_goes_on_from_the_tv() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    world.sits(ANN, ANNS, true);
    let project = json!({"name": "Rivers", "books": [BOOK]});
    let (status, project) = world.send(ANN, Method::POST, "me/ai/projects", Some(&project)).await;
    assert_eq!(status, 200, "{project}");
    let chat = json!({"mode": "ask", "project": project["id"]});
    let (_, chat) = world.send(ANN, Method::POST, "me/ai/threads", Some(&chat)).await;
    let thread = chat["id"].as_str().unwrap();
    let steps = [
        Step::Call("search_book", json!({"book_id": BOOK, "query": "lantern"})),
        say(&["She carried it."]),
    ];
    world.script.steps.lock().unwrap().extend(steps);
    assert_eq!(world.asks_on(ANNS, thread, "Who had the lantern?").await.0, 200);
    let answer = world.answered(ANN, thread).await;
    assert_eq!(text_of(&answer), "She carried it.");
    let parts = answer["parts"].as_array().unwrap().iter();
    assert_eq!(parts.filter(|part| part["book"] == BOOK).count(), 1, "{answer}");
    let (_, listed) = world
        .through(&tv(ANNS), Method::GET, "display/me/ai/threads", None)
        .await;
    assert_eq!(listed["threads"][0]["projectName"], "Rivers", "{listed}");
}

#[tokio::test]
async fn turning_it_off_stops_the_answer_the_tv_waits_for() {
    let world = World::new();
    world.sits(ANN, ANNS, true);
    let thread = world.starts(ANNS).await;
    let steps = [say(&["Mara walked "]), Step::Hang];
    world.script.steps.lock().unwrap().extend(steps);
    assert_eq!(world.asks_on(ANNS, &thread, "Who walked there?").await.0, 200);
    world.script.reached.notified().await;
    let live = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    assert!(live["thread"]["liveTask"].is_string(), "{live}");
    assert_eq!(world.lends(BOB, ANNS, false).await, 404, "only Ann may choose");
    assert_eq!(world.lends(ANN, ANNS, false).await, 204);
    world.answered(ANN, &thread).await;
    let refused = world.asks_on(ANNS, &thread, "And then?").await;
    assert_eq!(code(&refused), OFF);
    assert_eq!(world.requests(), 1);
    assert_eq!(world.lends(ANN, ANNS, true).await, 204);
    world.script.steps.lock().unwrap().push_back(say(&["She rested."]));
    assert_eq!(world.asks_on(ANNS, &thread, "And then?").await.0, 200);
    assert_eq!(text_of(&world.answered(ANN, &thread).await), "She rested.");
}

#[tokio::test]
async fn an_answer_asked_for_on_the_phone_goes_on_when_the_tv_is_turned_off() {
    let world = World::new();
    world.sits(ANN, ANNS, true);
    let thread = world.chat(ANN).await;
    world
        .begin(ANN, &thread, "Who walked there?", vec![say(&["Mara "]), Step::Hang])
        .await;
    world.script.reached.notified().await;
    assert_eq!(world.lends(ANN, ANNS, false).await, 204);
    let live = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    assert!(live["thread"]["liveTask"].is_string(), "{live}");
}

#[tokio::test]
async fn an_answer_that_comes_after_the_switch_is_dropped() {
    let world = World::new();
    world.sits(ANN, ANNS, true);
    let thread = world.starts(ANNS).await;
    let steps = [Step::TakenBack, say(&["Mara did."])];
    world.script.steps.lock().unwrap().extend(steps);
    assert_eq!(world.asks_on(ANNS, &thread, "Who walked there?").await.0, 200);
    let answer = world.answered(ANN, &thread).await;
    assert_eq!(answer["parts"][0]["code"], "tv_ai_off", "{answer}");
}

#[tokio::test]
async fn two_readers_on_one_tv_choose_for_themselves() {
    let world = World::new();
    world.sits(ANN, ANNS, false);
    world.sits(BOB, BOBS, true);
    let refused = world
        .posts(&tv(ANNS), "display/me/ai/threads", json!({"mode": "ask", "book": BOOK}))
        .await;
    assert_eq!(code(&refused), OFF);
    let thread = world.starts(BOBS).await;
    world.script.steps.lock().unwrap().push_back(say(&["Mara did."]));
    assert_eq!(world.asks_on(BOBS, &thread, "Who walked there?").await.0, 200);
    assert_eq!(text_of(&world.answered(BOB, &thread).await), "Mara did.");
    assert_eq!(world.lends(ANN, BOBS, false).await, 404);
    assert_eq!(world.lends(BOB, BOBS, false).await, 204);
    assert_eq!(world.lends(ANN, ANNS, true).await, 204);
    assert_eq!(code(&world.asks_on(BOBS, &thread, "And then?").await), OFF);
    world.starts(ANNS).await;
}

#[tokio::test]
async fn a_tv_on_plans_only_answers_with_the_plan_and_refuses_what_costs_money() {
    let world = World::new();
    world.seated(ANN, ANNS, 2);
    let thread = world.starts(ANNS).await;
    assert_eq!(world.paid_refusal(&thread).await, "tv_ai_by_use_off");
    let ask = json!({"question": "Who is Mara?", "choice": "account:paid"});
    let refused = world.posts(&tv(ANNS), &format!("display/books/{BOOK}/ask"), ask).await;
    assert_eq!(code(&refused), COSTS, "{}", refused.1);
    assert_eq!(world.requests(), 0, "nothing was spent");
    world.script.steps.lock().unwrap().push_back(say(&["Mara did."]));
    assert_eq!(world.asks_on(ANNS, &thread, "Who walked there?").await.0, 200);
    assert_eq!(text_of(&world.answered(ANN, &thread).await), "Mara did.");
}

#[tokio::test]
async fn a_tv_with_the_second_yes_may_spend() {
    let world = World::new();
    world.seated(ANN, ANNS, 2);
    let thread = world.starts(ANNS).await;
    assert_eq!(world.chooses(ANNS, json!({"on": true, "byUse": true})).await, 204);
    world.script.steps.lock().unwrap().push_back(say(&["Mara did."]));
    let sent = world.asks_paid(ANNS, &thread).await;
    assert_eq!(sent.0, 200, "{}", sent.1);
    assert_eq!(text_of(&world.answered(ANN, &thread).await), "Mara did.");
}

#[tokio::test]
async fn turning_the_second_switch_off_stops_only_the_answer_that_costs_money() {
    for paid in [true, false] {
        let world = World::new();
        world.sits(ANN, ANNS, true);
        let thread = world.starts(ANNS).await;
        let steps = [say(&["Mara walked "]), Step::Hang];
        world.script.steps.lock().unwrap().extend(steps);
        let sent = if paid {
            world.asks_paid(ANNS, &thread).await
        } else {
            world.asks_on(ANNS, &thread, "Who walked there?").await
        };
        assert_eq!(sent.0, 200, "{}", sent.1);
        world.script.reached.notified().await;
        assert_eq!(world.chooses(ANNS, json!({"on": true, "byUse": false})).await, 204);
        if paid {
            world.answered(ANN, &thread).await;
            assert_eq!(world.paid_refusal(&thread).await, "tv_ai_by_use_off");
            continue;
        }
        let live = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
        assert!(live["thread"]["liveTask"].is_string(), "{live}");
        assert_eq!(world.lends(ANN, ANNS, false).await, 204);
        world.answered(ANN, &thread).await;
    }
}

#[tokio::test]
async fn an_answer_that_costs_money_is_dropped_when_the_yes_goes_while_it_starts() {
    let world = World::new();
    world.sits(ANN, ANNS, true);
    let thread = world.starts(ANNS).await;
    let steps = [Step::OnlyPlans, say(&["Mara did."])];
    world.script.steps.lock().unwrap().extend(steps);
    assert_eq!(world.asks_paid(ANNS, &thread).await.0, 200);
    let answer = world.answered(ANN, &thread).await;
    assert_eq!(answer["parts"][0]["code"], "tv_ai_by_use_off", "{answer}");
}

#[tokio::test]
async fn connecting_a_first_key_leaves_the_readers_tvs_on_the_plan() {
    let world = World::new();
    world.sits(ANN, ANNS, true);
    world.sits(BOB, BOBS, true);
    let key = json!({"secret": "a-made-up-key-for-this-test"});
    let path = "me/credentials/intelligence/openrouter";
    let linked = world.through(&phone(ANN), Method::PUT, path, Some(key.clone())).await;
    assert_eq!(linked.0, 200, "{}", linked.1);
    assert_eq!((world.own_ai(ANNS), world.own_ai(BOBS)), (2, 1));
    assert_eq!(world.chooses(ANNS, json!({"on": true, "byUse": true})).await, 204);
    let again = world.through(&phone(ANN), Method::PUT, path, Some(key)).await;
    assert_eq!(again.0, 200, "{}", again.1);
    assert_eq!(
        world.own_ai(ANNS),
        1,
        "a new key for the same account asks nothing again"
    );
}

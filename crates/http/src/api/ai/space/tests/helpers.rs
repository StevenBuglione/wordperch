use axum::http::Method;
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_mcp_api::desk::PageDesk;

use super::script::{Step, say};
use super::world::{ANN, BOOK, OTHER_BOOK, World};

pub(in crate::api) const DAY: &str = "rules.pick.when.0.time.day";
const LENGTH: &str = "choices.evening";
pub(in crate::api) const TOOLS: [&str; 3] = ["list_helpers", "describe_helper", "change_helper"];
pub(in crate::api) const ASKS: &str = "Can my Sunday book come on Saturday?";

pub(in crate::api) fn stocked() -> World {
    let world = World::new();
    world
        .db
        .execute(
            "INSERT INTO catalog_sync(principal_id,connection_id,started_at,finished_at,series_total,series_done)
             VALUES(?,'c1',4000000000,4000000000,2,2)",
            [ANN],
        )
        .unwrap();
    for (book, title, upstream, words) in [(BOOK, "The Lantern", 10, 20_000), (OTHER_BOOK, "The River", 11, 30_000)] {
        world
            .db
            .execute(
                "INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,
                     book_count,seen,first_book,author)
                 VALUES('c1',?1,1,?2,lower(?2),'2026-04-01','2026-04-01',1,1,?3,'Mae Linden')",
                params![upstream, title, book],
            )
            .unwrap();
        world
            .db
            .execute(
                "INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,
                     sort_title,added_at,word_count,pages,genres)
                 VALUES('c1',?1,?1*10+1,?2,?2,1,?3,lower(?3),'2026-04-01',?4,100,'[]')",
                params![upstream, book, title, words],
            )
            .unwrap();
    }
    world
}

pub(in crate::api) async fn ask(world: &World, method: Method, path: &str, body: &Value) -> (u16, Value) {
    world.send(ANN, method, path, Some(body)).await
}

pub(in crate::api) async fn kept(world: &World, nth: u8) -> Value {
    let asked = json!({ "example": "sunday-pick", "changes": [], "zone": "America/New_York" });
    let (status, preview) = ask(world, Method::POST, "me/helpers/preview", &asked).await;
    assert_eq!(status, 200, "{preview}");
    let mut keep = asked;
    keep["operationId"] = format!("00000000-0000-4000-8000-00000000000{nth}").into();
    keep["fingerprint"] = preview["fingerprint"].clone();
    let (status, page) = ask(world, Method::POST, "me/helpers", &keep).await;
    assert_eq!(status, 200, "{page}");
    page
}

pub(in crate::api) fn path(helper: &Value) -> String {
    format!("me/helpers/{}", helper["id"].as_str().unwrap())
}

pub(in crate::api) fn key(helper: &Value) -> String {
    PageDesk::default().helper(helper["id"].as_str().unwrap())
}

fn list() -> Step {
    Step::Call("list_helpers", json!({}))
}

fn change(helper: &Value, place: &str, value: &str) -> Step {
    let changes = json!([{ "place": place, "value": value }]);
    Step::Call("change_helper", json!({ "helper": key(helper), "changes": changes }))
}

fn cards(answer: &Value) -> Vec<Value> {
    let parts = answer["parts"].as_array().unwrap().iter();
    let cards = parts.filter(|part| part["type"] == "card");
    cards
        .map(|card| {
            assert_eq!(card["kind"], "helper-change");
            card["data"].clone()
        })
        .collect()
}

pub(in crate::api) fn words(sentences: &Value) -> String {
    let sentences = sentences.as_array().unwrap().iter();
    let words = sentences.flat_map(|sentence| sentence.as_array().unwrap());
    words.map(|word| word["text"].as_str().unwrap()).collect()
}

pub(in crate::api) fn keep(card: &Value) -> Value {
    json!({ "changes": card["changes"], "from": card["from"], "to": card["to"] })
}

async fn refused(world: &World, thread: &str, text: &str, steps: Vec<Step>) -> Value {
    let steps = steps.into_iter().chain([say(&["All right."])]).collect();
    let answer = world.ask(ANN, thread, text, steps).await;
    assert_eq!(cards(&answer), Vec::<Value>::new());
    world.last_told()["error"].clone()
}

#[tokio::test]
async fn a_change_asked_for_in_a_chat_waits_for_the_readers_keep() {
    let world = stocked();
    let helper = kept(&world, 1).await;
    let thread = world.chat_about(ANN, None).await;
    let steps = vec![
        list(),
        Step::Call("describe_helper", json!({ "helper": key(&helper) })),
        change(&helper, DAY, "saturday"),
        say(&["It would come on Saturdays instead."]),
    ];
    let answer = world.ask(ANN, &thread, ASKS, steps).await;
    let told = world.script.told.lock().unwrap().clone();
    assert_eq!(told[0]["helpers"][0]["helper"], key(&helper));
    assert_eq!(told[0]["helpers"][0]["state"], "on");
    let day = told[1]["can_change"].as_array().unwrap().iter();
    let day = day.clone().find(|word| word["place"] == DAY).unwrap();
    assert_eq!(day["now"], "sunday");
    let saturday = json!({ "value": "saturday", "words": "Saturday" });
    assert!(day["values"].as_array().unwrap().contains(&saturday), "{day}");
    assert_eq!(told[2]["kept"], false);

    let cards = cards(&answer);
    let [card] = cards.as_slice() else {
        panic!("one card: {answer}")
    };
    assert!(words(&card["now"]).contains("Sunday"), "{card}");
    assert!(words(&card["then"]).contains("Saturday"), "{card}");
    let changed = card["then"][0].as_array().unwrap().iter();
    let changed: Vec<&Value> = changed.filter(|word| word["changed"] == true).collect();
    assert_eq!(changed.len(), 1, "{card}");
    assert_eq!(answer["parts"].as_array().unwrap().last().unwrap()["type"], "card");

    let own = path(&helper);
    let still = world.get(ANN, &own).await;
    assert_eq!(
        (&still["fingerprint"], &still["sentences"]),
        (&card["from"], &helper["sentences"])
    );
    for _ in 0..2 {
        let (status, page) = ask(&world, Method::PATCH, &own, &keep(card)).await;
        assert_eq!((status, &page["fingerprint"]), (200, &card["to"]), "{page}");
        assert!(page["next"].as_str().unwrap().contains("Saturday"), "{page}");
    }
    let history = world.get(ANN, &format!("{own}/history")).await;
    assert_eq!(history["versions"].as_array().unwrap().len(), 2);

    world.ask(ANN, &thread, "Thanks.", vec![say(&["Any time."])]).await;
    let asked = world.script.asked.lock().unwrap().last().unwrap().whole.clone();
    assert!(asked.contains("Suggested a change to a helper"), "{asked}");
    assert!(!asked.contains(card["to"].as_str().unwrap()), "{asked}");
}

#[tokio::test]
async fn a_suggestion_is_refused_once_the_helper_is_no_longer_what_it_was() {
    let world = stocked();
    let helper = kept(&world, 1).await;
    let thread = world.chat_about(ANN, None).await;
    let steps = vec![list(), change(&helper, DAY, "saturday"), say(&["Like this?"])];
    let card = cards(&world.ask(ANN, &thread, ASKS, steps).await).remove(0);
    let own = path(&helper);
    let by_hand = json!({ "changes": [{ "place": LENGTH, "value": "60" }] });
    assert_eq!(ask(&world, Method::PATCH, &own, &by_hand).await.0, 200);
    let (status, body) = ask(&world, Method::PATCH, &own, &keep(&card)).await;
    assert_eq!((status, &body["code"]), (409, &json!("helper_changed")));
    let mut other = keep(&card);
    other["from"] = world.get(ANN, &own).await["fingerprint"].clone();
    let (status, body) = ask(&world, Method::PATCH, &own, &other).await;
    assert_eq!(
        (status, &body["code"]),
        (409, &json!("helper_changed")),
        "not what was shown"
    );
    let alone = json!({ "on": false, "from": card["from"] });
    assert_eq!(ask(&world, Method::PATCH, &own, &alone).await.0, 422);
    assert!(
        !world.get(ANN, &own).await["next"]
            .as_str()
            .unwrap()
            .contains("Saturday")
    );
}

#[tokio::test]
async fn only_the_readers_own_words_ask_for_a_change() {
    let world = stocked();
    let helper = kept(&world, 1).await;
    let thread = world.chat(ANN).await;
    for text in ["Who is Mara?", "What does my Sunday helper do?", "Leave it on Sunday."] {
        let steps = vec![list(), change(&helper, DAY, "saturday")];
        assert_eq!(
            refused(&world, &thread, text, steps).await,
            "helper_not_asked",
            "{text}"
        );
    }
    let steps = vec![say(&["Saturday morning, or Saturday evening?"])];
    world.ask(ANN, &thread, ASKS, steps).await;
    let steps = vec![list(), change(&helper, DAY, "saturday"), say(&["Like this?"])];
    let answer = world.ask(ANN, &thread, "The first one.", steps).await;
    assert_eq!(cards(&answer).len(), 1, "an answer to the agent's own question");
}

#[tokio::test]
async fn a_suggestion_stays_within_what_the_reader_could_change_by_hand() {
    let world = stocked();
    let helper = kept(&world, 1).await;
    let thread = world.chat_about(ANN, None).await;
    let unread = vec![change(&helper, DAY, "saturday")];
    assert_eq!(refused(&world, &thread, ASKS, unread).await, "helper_read_first");
    for (place, value, error) in [
        (DAY, "sunday", "helper_same"),
        (DAY, "someday", "invalid_helper"),
        (LENGTH, "9000", "invalid_helper"),
        ("rules.pick.then.1.message.text", "Hello", "invalid_helper"),
        ("name", "Mine", "invalid_helper"),
    ] {
        let steps = vec![list(), change(&helper, place, value)];
        assert_eq!(refused(&world, &thread, ASKS, steps).await, error, "{place} {value}");
    }
    let twice = json!([{ "place": DAY, "value": "monday" }, { "place": DAY, "value": "friday" }]);
    let twice = Step::Call("change_helper", json!({ "helper": key(&helper), "changes": twice }));
    assert_eq!(
        refused(&world, &thread, ASKS, vec![list(), twice]).await,
        "invalid_helper"
    );
}

#[tokio::test]
async fn an_answer_corrects_itself_and_suggests_for_three_helpers_at_most() {
    let world = stocked();
    let mut helpers = Vec::new();
    for nth in 1..=4 {
        helpers.push(kept(&world, nth).await);
    }
    let thread = world.chat_about(ANN, None).await;
    let mut steps = vec![list(), change(&helpers[0], DAY, "friday")];
    steps.extend(helpers.iter().map(|helper| change(helper, DAY, "saturday")));
    steps.push(say(&["Like this?"]));
    let cards = cards(&world.ask(ANN, &thread, ASKS, steps).await);
    assert_eq!(world.last_told()["error"], "helper_suggestions");
    assert_eq!(cards.len(), 3);
    assert!(
        cards.iter().all(|card| card["changes"][0]["value"] == "saturday"),
        "{cards:?}"
    );
}

#[tokio::test]
async fn an_answer_that_says_nothing_leaves_no_card() {
    let world = stocked();
    let helper = kept(&world, 1).await;
    let thread = world.chat_about(ANN, None).await;
    let steps = vec![list(), change(&helper, DAY, "saturday"), Step::Nothing];
    let answer = world.ask(ANN, &thread, ASKS, steps).await;
    assert_eq!(cards(&answer), Vec::<Value>::new());
}

#[tokio::test]
async fn the_helper_tools_are_there_only_for_a_reader_who_has_helpers() {
    let world = stocked();
    let thread = world.chat_about(ANN, None).await;
    let offered = async || {
        world.ask(ANN, &thread, "Hello.", vec![say(&["Hello."])]).await;
        let names = world.script.asked.lock().unwrap().last().unwrap().names.clone();
        TOOLS.map(|tool| names.iter().any(|name| name == tool))
    };
    assert_eq!(offered().await, [false; 3], "none yet");
    kept(&world, 1).await;
    assert_eq!(offered().await, [true; 3]);
    let off = "INSERT INTO helper_server(id,off) VALUES(1,1) ON CONFLICT DO UPDATE SET off=1";
    world.db.execute(off, []).unwrap();
    assert_eq!(offered().await, [false; 3], "turned off");
}

#[tokio::test]
async fn a_private_book_in_a_helper_never_reaches_the_ai() {
    let world = stocked();
    let helper = kept(&world, 1).await;
    let press = json!({ "operationId": "00000000-0000-4000-8000-000000000009", "rule": "pick" });
    let (status, page) = ask(&world, Method::POST, &format!("{}/press", path(&helper)), &press).await;
    assert_eq!(status, 200, "{page}");
    let picked = page["card"]["books"][0].clone();
    let thread = world.chat_about(ANN, None).await;
    let look = || vec![list(), Step::Call("describe_helper", json!({ "helper": key(&helper) }))];
    let told = async |steps: Vec<Step>| {
        let steps = steps.into_iter().chain([say(&["All right."])]).collect();
        world.ask(ANN, &thread, ASKS, steps).await;
        world.script.told.lock().unwrap().clone()
    };
    let open = told(look()).await;
    assert_eq!(open[1]["lately"][0]["books"], json!([picked["title"]]));
    world
        .db
        .execute(
            "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)",
            [ANN, picked["id"].as_str().unwrap()],
        )
        .unwrap();
    let hidden = told(look()).await;
    assert_eq!(hidden[1]["lately"][0]["books"], json!([]));
    assert!(!format!("{hidden:?}").contains(picked["title"].as_str().unwrap()));

    let file: String = world
        .db
        .query_row("SELECT file FROM helper", [], |row| row.get(0))
        .unwrap();
    let mut file: Value = serde_json::from_str(&file).unwrap();
    file["choices"]["one"] = json!({ "label": "Which book", "kind": "book", "optional": true });
    let mut chosen: String = world
        .db
        .query_row("SELECT chosen FROM helper", [], |row| row.get(0))
        .unwrap();
    chosen.insert_str(1, &format!("\"one\":{{\"book\":{}}},", picked["id"]));
    world
        .db
        .execute("UPDATE helper SET file=?, chosen=?", [file.to_string(), chosen])
        .unwrap();
    let mut steps = look();
    steps.push(change(&helper, DAY, "saturday"));
    let shut = told(steps).await;
    assert_eq!(shut[0]["helpers"][0]["does"], Value::Null, "{shut:?}");
    assert_eq!([&shut[1]["error"], &shut[2]["error"]], ["helper_private"; 2]);
}

#[tokio::test]
async fn a_helper_that_cannot_be_read_is_only_named() {
    let world = stocked();
    let good = kept(&world, 1).await;
    let broken = kept(&world, 2).await;
    world
        .db
        .execute(
            "UPDATE helper SET file='{}' WHERE id=?",
            [broken["id"].as_str().unwrap()],
        )
        .unwrap();
    let thread = world.chat_about(ANN, None).await;
    let steps = vec![
        list(),
        change(&broken, DAY, "saturday"),
        change(&good, DAY, "saturday"),
        say(&["Like this?"]),
    ];
    let answer = world.ask(ANN, &thread, ASKS, steps).await;
    let told = world.script.told.lock().unwrap().clone();
    let listed = told[0]["helpers"].as_array().unwrap().iter();
    let listed = listed.clone().find(|one| one["helper"] == key(&broken)).unwrap();
    assert!(listed["does"].is_null() && listed["note"].is_string(), "{listed}");
    assert_eq!(told[1]["error"], "helper_failed");
    assert_eq!(cards(&answer).len(), 1);
}

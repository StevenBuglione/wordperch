use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, header};
use serde_json::{Value, json};
use wordperch_signals::event::Failed;
use wordperch_signals::{hub, record};
use wordperch_telemetry_api::{Gauges, Records as _};

use super::super::watch::watched;
use super::super::{keep, packed};
use super::{SPAN, TRACE, on_disk, unpacked};
use crate::api::ai::space::tests::script::{Step, say, think};
use crate::api::ai::space::tests::world::{ANN, BOB, BOOK, World};

const QUESTION: &str = "Who walked past the crooked stones?";
const THOUGHT: &str = "The lantern gives it away, surely.";
const ANSWER: &str = "Mara did, with her lantern.";

async fn asked(world: &World, reader: &str, thread: &str) {
    world.script.steps.lock().unwrap().extend([
        think(&[THOUGHT]),
        Step::Call("search_chats", json!({ "query": "crooked stones" })),
        say(&["Mara did, ", "with her lantern."]),
    ]);
    let body = json!({
        "text": QUESTION,
        "choice": { "account": "account:small" },
        "operationId": wordperch_store::uuid().unwrap(),
    });
    let token = if reader == ANN { "A" } else { "B" }.repeat(43);
    let sent = Request::builder()
        .method("POST")
        .uri(format!("/api/v2/me/ai/threads/{thread}/messages"))
        .header(header::COOKIE, format!("wordperch-reader={token}"))
        .header(header::ORIGIN, "https://books.test")
        .header(header::CONTENT_TYPE, "application/json")
        .header("traceparent", format!("00-{TRACE}-{SPAN}-01"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let reply = Box::pin(watched(&world.api, sent, |request| async {
        Box::pin(world.api.serve(request)).await.unwrap()
    }))
    .await;
    let status = reply.status();
    let told = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&told));
    for _ in 0..500 {
        let page = world.get(reader, &format!("me/ai/threads/{thread}")).await;
        if page["thread"]["liveTask"].is_null() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the answer never came");
}

fn file(world: &World, reader: Option<&str>) -> String {
    unpacked(&packed(&*world.api.records().unwrap(), reader, reader).unwrap())
}

fn has(line: &Value, text: &str) {
    assert!(line["attributes"].to_string().contains(text), "{text}: {line}");
}

#[tokio::test]
async fn one_question_is_followed_from_the_tap_to_the_answer() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    hub::develop([(ANN.to_owned(), i64::MAX)]);
    let thread = world.chat(ANN).await;
    asked(&world, ANN, &thread).await;
    keep::collect(&world.api, true).await.unwrap();

    let told: Vec<Value> = file(&world, Some(ANN))
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["trace_id"] == TRACE && line["level"] == "development")
        .collect();
    let event = |name: &str| {
        let found = told.iter().find(|line| line["event"] == name);
        found.unwrap_or_else(|| panic!("no {name}: {told:#?}"))
    };
    let request = event("request");
    assert_eq!(request["parent_span_id"], SPAN, "the app's own span is the parent");
    has(event("prompt"), QUESTION);
    has(event("prompt"), "small");
    has(event("thinking"), THOUGHT);
    let tool = event("tool");
    assert_eq!(tool["attributes"]["gen_ai.tool.name"], "search_chats");
    has(tool, "crooked stones");
    let result = tool["attributes"]["gen_ai.tool.call.result"].as_str().unwrap();
    assert!(!result.is_empty(), "{tool}");
    has(event("answer"), ANSWER);
    let turn = event("turn");
    assert_eq!(turn["attributes"]["wordperch.outcome"], "done");
    assert!(turn["duration_ms"].is_i64() && turn["attributes"]["wordperch.ai.first_word.ms"].is_i64());
    assert_eq!(
        turn["parent_span_id"], request["span_id"],
        "the turn hangs under the request"
    );
    assert_eq!(tool["parent_span_id"], turn["span_id"], "the tool hangs under the turn");

    let path = format!("me/ai/threads/{thread}");
    assert_eq!(world.send(ANN, Method::DELETE, &path, None).await.0, 204);
    keep::collect(&world.api, false).await.unwrap();
    let left = on_disk(&world.api.config.state);
    for text in [QUESTION, THOUGHT, ANSWER, "crooked stones"] {
        assert!(!left.contains(text), "deleting the chat left {text:?} behind");
    }
}

#[tokio::test]
async fn a_reader_who_did_not_turn_it_on_leaves_no_words_behind() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    world.read(BOB, "e1", "one", 900);
    hub::develop([(ANN.to_owned(), i64::MAX)]);
    hub::export(true);
    let thread = world.chat(BOB).await;
    asked(&world, BOB, &thread).await;
    let records = world.api.records().unwrap();
    let batch = records.collect(record::now(), Gauges::default()).unwrap().unwrap();
    let sent: String = batch
        .parts()
        .map(|(_, body)| String::from_utf8(body).unwrap())
        .collect();
    let held = on_disk(&world.api.config.state);
    assert!(
        sent.contains(TRACE) && held.contains(TRACE),
        "the turn itself is recorded"
    );
    for (place, whole) in [("export", sent), ("disk", held), ("file", file(&world, None))] {
        for text in [QUESTION, THOUGHT, ANSWER, "crooked", "Mara", "lantern", &thread] {
            assert!(!whole.contains(text), "{text} is in the {place}");
        }
    }
}

#[tokio::test]
async fn deleting_a_note_deletes_what_was_recorded_about_it() {
    const NOTE: &str = "She keeps the lantern lit for someone";
    const ID: &str = "00000000-0000-4000-8000-000000000077";
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    world
        .db
        .execute(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,
                created_at,updated_at) VALUES(?1,?2,?3,'e1','one',1,18,'the lantern swung',?4,1,1,1)",
            rusqlite::params![ID, ANN, BOOK, NOTE],
        )
        .unwrap();
    hub::develop([(ANN.to_owned(), i64::MAX)]);
    let development = hub::development(ANN).unwrap();
    wordperch_signals::send(Failed::of(&development, "tool", &format!("read the note: {NOTE}")));
    wordperch_signals::send(Failed::of(&development, "tool", "nothing about the note"));
    keep::collect(&world.api, true).await.unwrap();
    assert!(on_disk(&world.api.config.state).contains(NOTE));
    let note = |method: &str, body: Body| {
        let sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/notes/{ID}"))
            .header(header::COOKIE, format!("wordperch-reader={}", "A".repeat(43)))
            .header(header::ORIGIN, "https://books.test")
            .header(header::CONTENT_TYPE, "application/json");
        Box::pin(world.api.serve(sent.body(body).unwrap()))
    };
    let edited = Body::from(json!({ "body": "Someone else entirely" }).to_string());
    assert_eq!(note("PATCH", edited).await.unwrap().status(), 200);
    assert_eq!(note("DELETE", Body::empty()).await.unwrap().status(), 204);
    keep::collect(&world.api, true).await.unwrap();
    let left = on_disk(&world.api.config.state);
    assert!(!left.contains(NOTE) && left.contains("nothing about the note"));
}

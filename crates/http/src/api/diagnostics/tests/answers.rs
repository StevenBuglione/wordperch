use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, header};
use serde_json::{Value, json};
use wordperch_core::language::Language;
use wordperch_signals::hub;
use wordperch_testkit::clock::Stopped;

use super::everything_kept;
use crate::api::ai::space::tests::script::{Step, say, think};
use crate::api::ai::space::tests::turns::reading_too_much;
use crate::api::ai::space::tests::world::{ANN, BOB, BOOK, OTHER_BOOK, World};

const QUESTION: &str = "Who walked past the crooked stones?";
const SHOWN: &str = "Mara walks by the stones.";
const AHEAD: &str = "Later Corvane takes the lantern.";
const AFTER: &str = "The lantern swings beside Mara.";
const ANSWER: &str = "She walks past them.";

fn develops(readers: &[&str]) {
    hub::develop(readers.iter().map(|reader| ((*reader).to_owned(), i64::MAX)));
}

async fn reading(reader: &str) -> (World, String) {
    let world = World::new();
    world.read(reader, "e1", "one", 900);
    let thread = world.chat(reader).await;
    (world, thread)
}

async fn kept(world: &World, reader: &str) -> (Vec<Value>, String) {
    let (file, disk) = everything_kept(&world.api, reader).await;
    let lines = file.lines().map(|line| serde_json::from_str(line).unwrap());
    (lines.collect(), disk)
}

fn events<'a>(lines: &'a [Value], level: &str, name: &str) -> Vec<&'a Value> {
    let told = |line: &&Value| line["level"] == level && line["event"] == name;
    lines.iter().filter(told).map(|line| &line["attributes"]).collect()
}

fn absent(world: &str, words: &[&str]) {
    for text in words {
        assert!(!world.contains(text), "{text:?} was recorded");
    }
}

async fn saved(world: &World, answers: i64) {
    for _ in 0..500 {
        if world.count("SELECT count(*) FROM ai_message WHERE role='assistant'") == answers {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the answer was never saved");
}

async fn sends(world: &World, method: &str, path: &str, body: &Value) {
    let sent = Request::builder()
        .method(method)
        .uri(format!("/api/v2/{path}"))
        .header(header::COOKIE, format!("wordperch-reader={}", "A".repeat(43)))
        .header(header::ORIGIN, "https://books.test")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    assert_eq!(Box::pin(world.api.serve(sent)).await.unwrap().status(), 200, "{path}");
}

async fn hide(world: &World, book: &str) {
    let path = format!("me/books/{book}/intelligence");
    sends(world, "PUT", &path, &json!({ "private": true, "revision": 0 })).await;
}

fn past_the_place() -> Vec<Step> {
    vec![
        think(&["Mara walks by the stones. ", "Later Cor", "vane takes the lantern. "]),
        Step::Call("list_chapters", json!({})),
        think(&[AFTER]),
        say(&[ANSWER]),
    ]
}

#[tokio::test]
async fn thinking_is_recorded_only_as_far_as_the_reader_may_see_it() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    world.ask(ANN, &thread, QUESTION, past_the_place()).await;
    let (lines, disk) = kept(&world, ANN).await;
    let thinking = events(&lines, "development", "thinking");
    assert_eq!(thinking.len(), 1, "{lines:#?}");
    assert_eq!(thinking[0]["message"].as_str().unwrap().trim(), SHOWN);
    for level in ["everyday", "development"] {
        let turn = events(&lines, level, "turn")[0];
        assert_eq!(turn["wordperch.ai.thinking.held_back"], "unread", "{turn}");
        assert_eq!(turn["wordperch.ai.thoughts"], 1, "{turn}");
        assert_eq!(turn["wordperch.ai.tools"], 1, "{turn}");
    }
    assert!(disk.contains(ANSWER));
    absent(&disk, &[AHEAD, "Corvane", "vane takes", AFTER]);
}

#[tokio::test]
async fn a_dropped_thought_takes_the_sentences_that_lean_on_it_out_of_the_records() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    let prose = " Slowly the grey water went on under the old bridge and out to the sea.".repeat(40);
    world
        .db
        .execute(
            "UPDATE reading_resource SET text=text||? WHERE edition_id='e1'",
            [prose],
        )
        .unwrap();
    let steps = vec![
        think(&[
            "Mara walks by the stones. ",
            "Perhaps Thaddeus has the letter. He hid it twice. ",
            "His cousin knows. ",
            "Mara walks past them. ",
        ]),
        say(&[ANSWER]),
    ];
    world.ask(ANN, &thread, QUESTION, steps).await;
    let (lines, disk) = kept(&world, ANN).await;
    let thinking = events(&lines, "development", "thinking");
    let told = thinking[0]["message"].as_str().unwrap();
    assert!(told.contains(SHOWN) && told.contains("Mara walks past them."), "{told}");
    absent(&disk, &["Thaddeus", "hid it twice", "His cousin"]);
}

#[tokio::test]
async fn an_everyday_answer_counts_its_steps_and_thinking_without_a_word() {
    develops(&[ANN]);
    let (world, thread) = reading(BOB).await;
    let asked = vec![
        think(&["Mara walks ", "by the stones. "]),
        Step::Call("search_book", json!({"query": "lantern"})),
        Step::Call("list_chapters", json!({})),
        think(&[AFTER]),
        say(&[ANSWER]),
    ];
    world.ask(BOB, &thread, QUESTION, asked).await;
    let (lines, disk) = kept(&world, BOB).await;
    let turn = events(&lines, "everyday", "turn")[0];
    assert_eq!(
        (&turn["wordperch.ai.thoughts"], &turn["wordperch.ai.tools"]),
        (&json!(2), &json!(2)),
        "{turn}"
    );
    assert_eq!(turn["wordperch.outcome"], "done");
    assert!(lines.iter().all(|line| line["level"] != "development"));
    absent(&disk, &[QUESTION, SHOWN, AFTER, ANSWER, "Mara", "lantern", BOOK]);
}

#[tokio::test]
async fn a_chat_without_a_book_records_its_steps_but_not_its_thinking() {
    develops(&[ANN]);
    let world = World::new();
    let thread = world.chat_about(ANN, None).await;
    let asked = vec![
        think(&["Corvane keeps the lantern. "]),
        Step::Call("search_library", json!({"query": "lantern"})),
        say(&["Try the first one."]),
    ];
    world.ask(ANN, &thread, "What shall I read?", asked).await;
    let (lines, disk) = kept(&world, ANN).await;
    assert!(events(&lines, "development", "thinking").is_empty(), "{lines:#?}");
    assert_eq!(events(&lines, "development", "tool").len(), 1);
    let turn = events(&lines, "everyday", "turn")[0];
    assert_eq!(turn["wordperch.ai.thinking.held_back"], "no_book", "{turn}");
    assert_eq!(turn["wordperch.ai.thoughts"], 0);
    assert!(disk.contains("Try the first one."));
    absent(&disk, &["Corvane"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn making_a_book_private_during_an_answer_deletes_and_stops_its_records() {
    const ELSEWHERE: &str = "What does the river carry?";
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    world.read(ANN, "e2", "one", 900);
    let whole = || vec![think(&["Mara walks by the stones. "]), say(&[ANSWER])];
    world.ask(ANN, &thread, QUESTION, whole()).await;
    let other = world.chat_about(ANN, Some(OTHER_BOOK)).await;
    world.ask(ANN, &other, ELSEWHERE, vec![say(&["Leaves."])]).await;
    let asked = vec![
        think(&["Mara walks by the stones. "]),
        Step::Held("search_book", json!({"query": "lantern"})),
        think(&["The lantern swings beside Mara. "]),
        say(&["She never said."]),
    ];
    world.begin(ANN, &thread, "And where did she go?", asked).await;
    world.script.reached.notified().await;
    let (_, before) = kept(&world, ANN).await;
    for text in [QUESTION, SHOWN, ANSWER, "And where did she go?", ELSEWHERE] {
        assert!(before.contains(text), "{text} was there");
    }
    hide(&world, BOOK).await;
    let (_, during) = kept(&world, ANN).await;
    let gone = [QUESTION, SHOWN, ANSWER, "And where did she go?"];
    absent(&during, &gone);
    drop(world.script.release.lock().unwrap().take());
    saved(&world, 3).await;
    let (lines, after) = kept(&world, ANN).await;
    absent(&after, &gone);
    absent(&after, &[AFTER, "She never said", "\"lantern\""]);
    assert!(after.contains(ELSEWHERE), "another book keeps its records");
    let turns = events(&lines, "everyday", "turn");
    let ended: Vec<&Value> = turns.iter().map(|turn| &turn["wordperch.outcome"]).collect();
    assert_eq!(ended, ["done", "done", "refused"]);
    assert_eq!(turns[2]["wordperch.ai.thinking.held_back"], "private_book");
}

#[tokio::test]
async fn a_private_book_leaves_no_record_under_any_id_or_from_a_device() {
    const NEWER: &str = "What does the river carry?";
    for (alias, work, hidden) in [
        (OTHER_BOOK, BOOK, BOOK),
        (OTHER_BOOK, BOOK, OTHER_BOOK),
        (BOOK, OTHER_BOOK, BOOK),
    ] {
        develops(&[ANN]);
        let (world, thread) = reading(ANN).await;
        world.read(ANN, "e2", "one", 900);
        world.ask(ANN, &thread, QUESTION, vec![say(&[ANSWER])]).await;
        let other = world.chat_about(ANN, Some(OTHER_BOOK)).await;
        world.ask(ANN, &other, NEWER, vec![say(&["Leaves."])]).await;
        world
            .db
            .execute("INSERT INTO work_alias(alias,work_id) VALUES(?,?)", [alias, work])
            .unwrap();
        hide(&world, hidden).await;
        let did = |book: &str, text: &str| {
            let at = wordperch_signals::record::now();
            json!({"kind": "action", "action": "searched", "at": at, "book": book, "text": text})
        };
        let batch = json!({
            "batch": format!("batch-{hidden}"),
            "app": {"platform": "ios", "version": "1.0"},
            "entries": [did(BOOK, "crooked"), did(OTHER_BOOK, "ferrying"), did("77", "allowed")],
        });
        sends(&world, "POST", "me/diagnostics/reports", &batch).await;
        let (_, disk) = kept(&world, ANN).await;
        absent(&disk, &[QUESTION, ANSWER, NEWER, "Leaves.", "crooked", "ferrying"]);
        assert!(disk.contains("allowed"));
    }
}

async fn ending(world: &World, words: &[&str], expected: &str) {
    let (lines, disk) = kept(world, ANN).await;
    let turn = lines
        .iter()
        .find(|line| line["level"] == "everyday" && line["event"] == "turn")
        .unwrap();
    assert_eq!(turn["attributes"]["wordperch.outcome"], expected, "{turn}");
    assert_ne!(turn["severity"], "error", "{turn}");
    let page = world.api.records().unwrap();
    let problems = wordperch_telemetry_api::Records::problems(&*page, None, 50, Language::English).unwrap();
    assert!(
        problems.iter().all(|problem| problem.severity != "error"),
        "{problems:?}"
    );
    absent(&disk, words);
}

#[tokio::test]
async fn an_answer_that_never_came_is_recorded_as_blank() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    world.ask(ANN, &thread, QUESTION, vec![Step::Nothing]).await;
    ending(&world, &[], "blank").await;
}

#[tokio::test]
async fn an_answer_that_was_refused_leaves_none_of_its_words() {
    const REPEATED: &str = "Who is Mara walking past the stones?";
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    world
        .ask(
            ANN,
            &thread,
            REPEATED,
            vec![say(&["Who is Mara ", "walking past the stones?"])],
        )
        .await;
    let (lines, _) = kept(&world, ANN).await;
    assert!(events(&lines, "development", "answer").is_empty(), "{lines:#?}");
    let turn = events(&lines, "development", "turn")[0];
    assert_eq!(turn["wordperch.ai.answer.held_back"], "blank", "{turn}");
    ending(&world, &[], "blank").await;
}

#[tokio::test]
async fn an_answer_that_looked_up_too_much_says_so() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    let mut asked: Vec<Step> = (0..42).map(|_| Step::Call("list_chapters", json!({}))).collect();
    asked.push(Step::Nothing);
    world.ask(ANN, &thread, QUESTION, asked).await;
    ending(&world, &[], "too_many_steps").await;
}

#[tokio::test]
async fn an_answer_that_read_too_much_says_so() {
    develops(&[ANN]);
    let (world, thread, asked) = reading_too_much().await;
    world.ask(ANN, &thread, "Read it all?", asked).await;
    ending(&world, &[], "too_much_text").await;
}

#[tokio::test]
async fn an_answer_that_ran_out_of_time_says_so() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    world
        .begin(ANN, &thread, QUESTION, vec![say(&["She walks but"]), Step::Hang])
        .await;
    world.script.reached.notified().await;
    let clock = Stopped::now();
    clock.passes(Duration::from_secs(601)).await;
    drop(clock);
    world.answered(ANN, &thread).await;
    ending(&world, &["She walks but"], "out_of_time").await;
}

#[tokio::test]
async fn a_stopped_answer_keeps_what_was_shown_and_drops_what_was_unfinished() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    let asked = vec![
        think(&["Mara walks by the stones. "]),
        say(&["She walks but"]),
        Step::Hang,
    ];
    world.begin(ANN, &thread, QUESTION, asked).await;
    world.script.reached.notified().await;
    let path = format!("me/ai/threads/{thread}/stop");
    assert_eq!(world.send(ANN, Method::POST, &path, None).await.0, 200);
    world.answered(ANN, &thread).await;
    let (lines, _) = kept(&world, ANN).await;
    let thinking = events(&lines, "development", "thinking");
    assert_eq!(thinking[0]["message"].as_str().unwrap().trim(), SHOWN);
    ending(&world, &["She walks but"], "stopped").await;
}

#[tokio::test]
async fn an_answer_about_a_book_that_became_private_is_refused_without_its_words() {
    develops(&[ANN]);
    let (world, thread) = reading(ANN).await;
    let asked = vec![
        think(&["Mara walks by the stones. "]),
        Step::Private(BOOK),
        say(&[ANSWER]),
    ];
    world.begin(ANN, &thread, QUESTION, asked).await;
    saved(&world, 1).await;
    ending(&world, &[QUESTION, SHOWN, ANSWER], "refused").await;
}

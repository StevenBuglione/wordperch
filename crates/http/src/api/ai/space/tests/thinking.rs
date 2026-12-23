use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use axum::http::Method;
use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde_json::{Value, json};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use super::script::{Step, say, think};
use super::world::{ANN, BOOK, World, first_text, text_of};

async fn reading() -> (World, String) {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    (world, thread)
}

fn thinking(message: &Value) -> Option<&Value> {
    let parts = message["parts"].as_array().unwrap();
    parts.iter().find(|part| part["type"] == "reasoning")
}

fn streamed(events: &[Value]) -> String {
    let deltas = events.iter().filter(|event| event["type"] == "reasoning");
    deltas.map(|event| event["delta"].as_str().unwrap()).collect()
}

fn kept_in(db: &Connection, words: &str) -> Vec<String> {
    let names = |sql: &str| -> Vec<String> {
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    let tables = names("SELECT name FROM sqlite_master WHERE type='table' AND sql NOT LIKE 'CREATE VIRTUAL%'");
    let holds = |table: &String| {
        let mut statement = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let columns = statement.column_count();
        let mut rows = statement.query([]).unwrap();
        let held = |value: ValueRef<'_>| {
            matches!(value, ValueRef::Text(bytes) | ValueRef::Blob(bytes)
                if String::from_utf8_lossy(bytes).contains(words))
        };
        while let Some(row) = rows.next().unwrap() {
            if (0..columns).any(|column| held(row.get_ref(column).unwrap())) {
                return true;
            }
        }
        false
    };
    tables.into_iter().filter(holds).collect()
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<String>>);

impl Visit for Log {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        writeln!(self.0.lock().unwrap(), "{field}={value:?}").unwrap();
    }
}

impl Subscriber for Log {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, span: &Attributes<'_>) -> Id {
        span.record(&mut self.clone());
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, values: &Record<'_>) {
        values.record(&mut self.clone());
    }

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        event.record(&mut self.clone());
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

#[tokio::test]
async fn a_reopened_chat_shows_thinking_and_steps_in_the_order_they_streamed() {
    let (world, thread) = reading().await;
    let live = world.follow(ANN);
    let asked = vec![
        think(&["The reader asks ", "about the lantern. Let me "]),
        think(&["look."]),
        Step::Call("list_chapters", json!({})),
        think(&["It swings early on."]),
        Step::Call("get_chapter", json!({"chapter": 1})),
        think(&["That is it."]),
        say(&["The lantern ", "swings."]),
    ];
    let answer = world.ask(ANN, &thread, "What does the lantern do?", asked).await;
    let events = live.await;
    let seen: Vec<(&str, &str)> = events
        .iter()
        .filter_map(|event| match event["type"].as_str().unwrap() {
            "reasoning" => {
                assert_eq!(event["source"], "summary", "{event}");
                Some(("thinking", event["delta"].as_str().unwrap().trim()))
            }
            "tool" => Some(("step", event["call"]["state"].as_str().unwrap())),
            "text" => Some(("text", event["delta"].as_str().unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("thinking", "The reader asks about the lantern."),
            ("thinking", "Let me look."),
            ("step", "running"),
            ("step", "done"),
            ("thinking", "It swings early on."),
            ("step", "running"),
            ("step", "done"),
            ("thinking", "That is it."),
            ("text", "The lantern"),
            ("text", " swings."),
        ]
    );
    let path = format!("me/ai/threads/{thread}");
    let (_, reopened) = world.send(ANN, Method::GET, &path, None).await;
    let kept = reopened["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(kept["parts"], answer["parts"]);
    let kept: Vec<(&str, &str)> = kept["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| {
            let words = part.get("text").or_else(|| part.get("tool")).unwrap();
            (part["type"].as_str().unwrap(), words.as_str().unwrap())
        })
        .collect();
    assert_eq!(
        kept,
        [
            ("reasoning", "The reader asks about the lantern. Let me look."),
            ("tool_call", "list_chapters"),
            ("reasoning", "It swings early on."),
            ("tool_call", "get_chapter"),
            ("reasoning", "That is it."),
            ("text", "The lantern swings."),
        ]
    );
    let part = thinking(&answer).unwrap();
    assert_eq!((&part["state"], &part["source"]), (&json!("done"), &json!("summary")));
    assert!(part["seconds"].as_i64().unwrap() >= 1, "{part}");
    assert_eq!(text_of(&answer), "The lantern swings.");
}

#[tokio::test]
async fn thinking_past_the_readers_place_is_never_shown_or_kept() {
    let (world, thread) = reading().await;
    let live = world.follow(ANN);
    let asked = vec![
        think(&[
            "Mara walks by the stones. ",
            "Later Cor",
            "vane takes the lantern. ",
            "That is sad. ",
        ]),
        say(&["She walks past the stones."]),
    ];
    let answer = world.ask(ANN, &thread, "Who is Mara?", asked).await;
    let shown = streamed(&live.await);
    assert_eq!(shown.trim(), "Mara walks by the stones.");
    assert_eq!(thinking(&answer).unwrap()["text"], "Mara walks by the stones.");
    for words in ["Later Cor", "vane takes", "That is sad"] {
        assert_eq!(kept_in(&world.db, words), Vec::<String>::new(), "{words}");
    }
    for (href, text) in first_text().iter().take(2) {
        world.read(ANN, "e1", href, i32::try_from(text.len()).unwrap());
    }
    world.read(ANN, "e1", "three", 3_000);
    let asked = vec![think(&["Corvane has the lantern now. "]), say(&["Corvane."])];
    let answer = world.ask(ANN, &thread, "Who has it?", asked).await;
    assert_eq!(
        thinking(&answer).unwrap()["text"],
        "Corvane has the lantern now.",
        "once the reader is there it may be shown"
    );
}

#[tokio::test]
async fn the_writer_the_model_and_the_calendar_cost_no_sentence() {
    let (world, thread) = reading().await;
    let prose = "The old road ran down to the water and nobody had walked it for years. ".repeat(80);
    world
        .db
        .execute_batch(&format!(
            "INSERT INTO reading_resource VALUES('e1','four','{prose}','x');
             INSERT INTO reading_block VALUES('e1','four','four',3,0,{},'x');
             INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,seen)
             VALUES('c1',10,1,'x','x','','',1);
             INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,book_id,copy_id,position,title,sort_title,added_at)
             VALUES('c1',10,101,'{BOOK}','{BOOK}',0,'x','x','');
             INSERT INTO catalog_writer VALUES('c1',10,101,7,'Ada Winterbourne',0);",
            prose.len()
        ))
        .unwrap();
    let kept = "I think Ada Winterbourne wrote it in English, and Claude read it on a Thursday.";
    let asked = vec![
        think(&[kept, " It recalls Saruman. He is her father. Mara walks."]),
        say(&["Yes."]),
    ];
    let answer = world.ask(ANN, &thread, "Who wrote it?", asked).await;
    assert_eq!(thinking(&answer).unwrap()["text"], format!("{kept} Mara walks."));
}

#[tokio::test]
async fn a_book_made_private_during_the_answer_ends_its_thinking() {
    let (world, thread) = reading().await;
    let live = world.follow(ANN);
    let asked = vec![
        think(&["Mara walks by the stones. ", "She "]),
        Step::Private(BOOK),
        think(&["The lantern swings beside Mara. "]),
        say(&["She walks."]),
    ];
    world.begin(ANN, &thread, "Who is Mara?", asked).await;
    let shown = streamed(&live.await);
    assert!(!shown.contains("swings beside"), "{shown}");
    assert_eq!(kept_in(&world.db, "walks by the stones."), ["ai_message"]);
    assert_eq!(kept_in(&world.db, "swings beside Mara"), Vec::<String>::new());
}

#[tokio::test]
async fn a_chat_without_a_book_shows_steps_but_no_words_it_cannot_check() {
    let world = World::new();
    let thread = world.chat_about(ANN, None).await;
    let live = world.follow(ANN);
    let asked = vec![
        think(&["Corvane keeps the lantern. "]),
        Step::Call("search_library", json!({"query": "lantern"})),
        say(&["Try the first one."]),
    ];
    let answer = world.ask(ANN, &thread, "What shall I read?", asked).await;
    let events = live.await;
    assert_eq!(streamed(&events), "");
    assert_eq!(events.iter().filter(|event| event["type"] == "tool").count(), 2);
    assert!(thinking(&answer).is_none(), "{answer}");
    assert_eq!(kept_in(&world.db, "Corvane keeps"), Vec::<String>::new());
}

#[tokio::test]
async fn stopping_ends_the_thinking_and_keeps_what_was_shown() {
    let (world, thread) = reading().await;
    let live = world.follow(ANN);
    let asked = vec![
        think(&["Mara walks by the stones. ", "And then she"]),
        Step::Hang,
        think(&[" goes on."]),
    ];
    world.begin(ANN, &thread, "Who is Mara?", asked).await;
    world.script.reached.notified().await;
    let path = format!("me/ai/threads/{thread}/stop");
    assert_eq!(world.send(ANN, Method::POST, &path, None).await.0, 200);
    let answer = world.answered(ANN, &thread).await;
    let part = thinking(&answer).unwrap();
    assert_eq!(
        (&part["text"], &part["state"]),
        (&json!("Mara walks by the stones."), &json!("done"))
    );
    let parts = answer["parts"].as_array().unwrap();
    assert!(parts.iter().any(|part| part["code"] == "ai_task_stopped"), "{answer}");
    assert_eq!(streamed(&live.await).trim(), "Mara walks by the stones.");
}

#[tokio::test]
async fn thinking_goes_with_its_chat_and_never_to_a_later_model_or_a_log() {
    let log = Log::default();
    let listening = tracing::subscriber::set_default(log.clone());
    tracing::info!("the log is heard");
    let (world, thread) = reading().await;
    let words = "Weighing how the stones matter";
    let asked = vec![think(&["Weighing how the stones matter. "]), say(&["They matter."])];
    let answer = world.ask(ANN, &thread, "Do the stones matter?", asked).await;
    assert!(thinking(&answer).unwrap()["text"].as_str().unwrap().contains(words));
    assert_eq!(kept_in(&world.db, words), ["ai_message"], "kept once, in the message");
    world
        .ask_model("large", ANN, &thread, "Why?", vec![say(&["Because."])])
        .await;
    let later = world.script.asked.lock().unwrap().last().unwrap().clone();
    assert!(
        later.whole.contains("They matter.") && !later.whole.contains(words),
        "{later:?}"
    );
    let told = world.told(ANN, "search_chats", json!({"query": "Weighing"})).await;
    assert!(!told.to_string().contains(words), "{told}");
    let path = format!("me/ai/threads/{thread}");
    assert_eq!(world.send(ANN, Method::DELETE, &path, None).await.0, 204);
    assert_eq!(kept_in(&world.db, words), Vec::<String>::new(), "deleted with the chat");
    drop(listening);
    let log = log.0.lock().unwrap();
    assert!(log.contains("the log is heard") && !log.contains(words), "{log}");
}

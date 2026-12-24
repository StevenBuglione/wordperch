use std::time::Duration;

use axum::http::Method;
use serde_json::{Value, json};
use wordperch_testkit::clock::Stopped;

use super::script::{Step, say};
use super::world::{ANN, BOOK, OTHER_BOOK, World, lines, text_of};

async fn reading() -> (World, String) {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    (world, thread)
}

fn steps(message: &Value) -> Vec<&Value> {
    let parts = message["parts"].as_array().unwrap().iter();
    parts.filter(|part| part["type"] == "tool_call").collect()
}

fn told<'a>(step: &'a Value, name: &str) -> &'a str {
    step[name].as_str().unwrap_or_default()
}

fn problem(message: &Value) -> &Value {
    let parts = message["parts"].as_array().unwrap();
    parts.iter().find(|part| part["type"] == "problem").unwrap()
}

async fn rpc(world: &World, tool: &str) -> (u16, Value) {
    use wordperch_intelligence_api::providers::turns::Turns as _;
    let token = world.script.token.lock().unwrap().clone();
    let desk = super::super::super::super::ai_turns::Desk(std::sync::Arc::downgrade(&world.api));
    let message = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": {"name": tool, "arguments": {}}});
    let (status, body) = desk.answer(format!("Bearer {token}"), message.to_string()).await;
    (status, serde_json::from_str(&body).unwrap_or_default())
}

#[tokio::test]
async fn an_answer_keeps_every_step_in_the_order_it_was_asked_then_the_text() {
    let (world, thread) = reading().await;
    let live = world.follow(ANN);
    let asked = vec![
        Step::Call("list_chapters", json!({})),
        Step::Call("search_book", json!({"query": "lantern"})),
        Step::Call("get_chapter", json!({"chapter": 1})),
        say(&["The lantern swings."]),
    ];
    let answer = world.ask(ANN, &thread, "What does the lantern do?", asked).await;
    let labels: Vec<&str> = steps(&answer).iter().map(|step| told(step, "label")).collect();
    assert_eq!(
        labels,
        [
            "Looked at the chapters",
            "Searched the book for “lantern”",
            "Read chapter 1"
        ]
    );
    assert!(steps(&answer).iter().all(|step| step["state"] == "done"));
    let kinds: Vec<&str> = answer["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| told(part, "type"))
        .collect();
    assert_eq!(kinds[..4], ["tool_call", "tool_call", "tool_call", "text"]);
    assert!(
        !answer.to_string().contains("Mara walked past"),
        "a step never carries the book's text"
    );
    let events = live.await;
    let seen: Vec<(&str, &str)> = events
        .iter()
        .filter(|event| event["type"] == "tool")
        .map(|event| (told(&event["call"], "tool"), told(&event["call"], "state")))
        .collect();
    assert_eq!(
        seen,
        [
            ("list_chapters", "running"),
            ("list_chapters", "done"),
            ("search_book", "running"),
            ("search_book", "done"),
            ("get_chapter", "running"),
            ("get_chapter", "done"),
        ]
    );
}

#[tokio::test]
async fn a_refused_lookup_is_streamed_and_saved_as_refused_with_its_reason() {
    let (world, thread) = reading().await;
    let live = world.follow(ANN);
    let asked = vec![
        Step::Call("get_chapter", json!({"chapter": 3})),
        Step::Call("list_chapters", json!({"book_id": OTHER_BOOK})),
        Step::Call("remember", json!({"text": "My password is hunter2", "kind": "view"})),
        Step::Private(BOOK),
        Step::Call("search_book", json!({"query": "lantern"})),
        say(&["I can't see that yet."]),
    ];
    world.ask(ANN, &thread, "What happens in chapter 3?", asked).await;
    let events = live.await;
    let refused: Vec<(&str, &str)> = events
        .iter()
        .filter(|event| event["type"] == "tool" && event["call"]["state"] != "running")
        .map(|event| {
            assert_eq!(event["call"]["state"], "refused", "{event}");
            (told(&event["call"], "tool"), told(&event["call"], "result"))
        })
        .collect();
    let expected = [
        ("get_chapter", "You haven't read that far yet"),
        ("list_chapters", "This chat is about one book only"),
        ("remember", "That looks private, so it wasn't kept"),
        ("search_book", "You keep this book private from AI"),
    ];
    assert_eq!(refused, expected);
    let heard = world.script.told.lock().unwrap().last().unwrap().to_string();
    assert!(heard.contains("no such book") && !heard.contains("private"), "{heard}");
    world.db.execute("DELETE FROM ai_book_policy", []).unwrap();
    let answer = world.answered(ANN, &thread).await;
    let saved: Vec<(&str, &str)> = steps(&answer)
        .iter()
        .map(|step| {
            assert_eq!(step["state"], "refused", "{step}");
            (told(step, "tool"), told(step, "result"))
        })
        .collect();
    assert_eq!(saved, expected);
    let whole = answer.to_string();
    assert!(!whole.contains("Corvane") && !whole.contains("hunter2"), "{whole}");
}

#[tokio::test]
async fn a_lookup_that_goes_wrong_is_failed_and_not_refused() {
    let (world, thread) = reading().await;
    let asked = vec![Step::Call("get_chapter", json!({})), say(&["Sorry."])];
    let answer = world.ask(ANN, &thread, "Read it to me?", asked).await;
    let step = steps(&answer)[0];
    assert_eq!(
        (&step["state"], told(step, "result")),
        (&json!("failed"), "Wrong arguments")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stopping_during_a_lookup_ends_its_token_and_keeps_the_steps() {
    let (world, thread) = reading().await;
    let asked = vec![
        Step::Call("list_chapters", json!({})),
        Step::Held("search_book", json!({"query": "lantern"})),
        say(&["Never said."]),
    ];
    world.begin(ANN, &thread, "Where is the lantern?", asked).await;
    world.script.reached.notified().await;
    assert_eq!(
        rpc(&world, "list_chapters").await.0,
        200,
        "the turn's token still works"
    );
    let path = format!("me/ai/threads/{thread}/stop");
    assert_eq!(world.send(ANN, Method::POST, &path, None).await.0, 200);
    let answer = world.answered(ANN, &thread).await;
    assert_eq!(rpc(&world, "list_chapters").await.0, 401, "a later call is refused");
    drop(world.script.release.lock().unwrap().take());
    let kept: Vec<(&str, &str)> = steps(&answer)
        .iter()
        .map(|step| (told(step, "tool"), told(step, "state")))
        .collect();
    assert_eq!(
        kept,
        [
            ("list_chapters", "done"),
            ("search_book", "failed"),
            ("list_chapters", "done")
        ]
    );
    assert_eq!(told(steps(&answer)[1], "result"), "Not finished");
    assert_eq!(problem(&answer)["code"], "ai_task_stopped");
    assert!(!answer.to_string().contains("Never said"), "{answer}");
    let task = answer["task"].as_str().unwrap();
    let status = |sql: &str| world.db.query_row(sql, [task], |r| r.get::<_, String>(0)).unwrap();
    assert_eq!(status("SELECT status FROM ai_task WHERE id=?"), "stopped");
    assert_ne!(status("SELECT state FROM ai_operation WHERE id=?"), "started");
}

#[tokio::test]
async fn too_many_lookups_end_the_turn_clearly_and_keep_its_steps() {
    let (world, thread) = reading().await;
    let mut asked: Vec<Step> = (0..42).map(|_| Step::Call("list_chapters", json!({}))).collect();
    asked.push(Step::Nothing);
    let answer = world.ask(ANN, &thread, "Look everywhere?", asked).await;
    let kept = steps(&answer);
    assert_eq!(kept.len(), 41, "forty lookups and one step for every refused one");
    assert!(kept[..40].iter().all(|step| step["state"] == "done"));
    assert_eq!(
        (&kept[40]["state"], told(kept[40], "result")),
        (&json!("refused"), "This answer has used all its lookups")
    );
    let ended = problem(&answer);
    assert_eq!(
        (told(ended, "code"), &ended["retryable"]),
        ("ai_turn_budget", &json!(true))
    );
    assert!(!answer.to_string().contains("Look everywhere?"), "{answer}");
}

pub(in crate::api) async fn reading_too_much() -> (World, String, Vec<Step>) {
    let world = World::new();
    world
        .db
        .execute_batch(
            "INSERT INTO library_series(id) VALUES('work-long');
             INSERT INTO library_copy VALUES('work-long','work-long','c1','10','102','origin',0,NULL);",
        )
        .unwrap();
    world.edition(
        "e3",
        "work-long",
        &[(
            "one",
            lines("Step #: Mara walked past the stones while the lantern swung.", 900),
        )],
    );
    world.read(ANN, "e3", "one", 45_000);
    let thread = world.chat_about(ANN, Some("work-long")).await;
    let read = |offset: i32| Step::Call("get_chapter", json!({"chapter": 1, "offset": offset}));
    let mut asked: Vec<Step> = (0..31).map(|at| read((at % 3) * 12_000)).collect();
    asked.extend([read(34_550), read(0), read(0)]);
    asked.push(Step::Nothing);
    (world, thread, asked)
}

#[tokio::test]
async fn too_much_text_ends_the_turn_clearly_and_keeps_its_steps() {
    let (world, thread, asked) = reading_too_much().await;
    let answer = world.ask(ANN, &thread, "Read it all?", asked).await;
    let kept = steps(&answer);
    let refused: Vec<_> = kept.iter().filter(|step| step["state"] == "refused").collect();
    assert!(!refused.is_empty(), "{answer}");
    assert_eq!(told(refused[0], "result"), "This answer has used all its lookups");
    let sent: i64 = kept.iter().filter_map(|step| step["chars"].as_i64()).sum();
    assert!((399_000..=400_000).contains(&sent), "{sent}");
    assert_eq!(problem(&answer)["code"], "ai_turn_budget");
}

#[tokio::test]
async fn a_turn_that_runs_out_of_time_ends_clearly_and_keeps_its_steps() {
    let (world, thread) = reading().await;
    let asked = vec![Step::Call("list_chapters", json!({})), Step::Hang];
    world.begin(ANN, &thread, "Take your time?", asked).await;
    world.script.reached.notified().await;
    let clock = Stopped::now();
    clock.passes(Duration::from_secs(599)).await;
    assert_eq!(rpc(&world, "list_chapters").await.0, 200);
    clock.passes(Duration::from_secs(2)).await;
    drop(clock);
    let answer = world.answered(ANN, &thread).await;
    assert_eq!(rpc(&world, "list_chapters").await.0, 401);
    assert_eq!(steps(&answer).len(), 2);
    assert_eq!(problem(&answer)["code"], "ai_turn_budget");
}

#[tokio::test]
async fn an_answer_that_never_came_says_so_and_never_repeats_the_question() {
    let (world, thread) = reading().await;
    let question = "Who is Mara walking past the stones?";
    let silent = vec![Step::Call("list_chapters", json!({})), Step::Nothing];
    let answer = world.ask(ANN, &thread, question, silent).await;
    assert_eq!(problem(&answer)["code"], "ai_answer_empty");
    assert_eq!((steps(&answer).len(), text_of(&answer).as_str()), (1, ""));
    for model in ["small", "strict"] {
        let answer = world
            .ask_model(
                model,
                ANN,
                &thread,
                question,
                vec![say(&["Who is Mara walking past the stones?"])],
            )
            .await;
        assert_eq!(problem(&answer)["code"], "ai_answer_empty", "{model}: {answer}");
        assert!(!answer.to_string().contains(question), "{model}: {answer}");
    }
}

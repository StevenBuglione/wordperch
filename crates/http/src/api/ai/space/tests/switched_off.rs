use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use serde_json::{Value, json};

use super::super::super::{Route, serve};
use super::helpers::{kept, path, stocked};
use super::script::{Step, say};
use super::world::{ANN, World, cookie_of, text_of};

const NOT_OFFERED: &str = "ai_provider_not_found";
const OPEN: &str = "SELECT count(*) FROM ai_operation WHERE finished_at IS NULL";

fn turn(world: &World, account: &'static str, on: bool) {
    let mut off = world.script.turned_off.lock().unwrap();
    if on {
        off.remove(account);
    } else {
        off.insert(account);
    }
}

fn problem(message: &Value) -> &Value {
    let parts = message["parts"].as_array().unwrap();
    parts.iter().find(|part| part["type"] == "problem").unwrap()
}

async fn refused(world: &World, thread: &str, question: &str) {
    let sent = world.requests();
    world.begin(ANN, thread, question, Vec::new()).await;
    let answer = world.answered(ANN, thread).await;
    assert_eq!(problem(&answer)["code"], NOT_OFFERED, "{answer}");
    assert_eq!(world.requests(), sent, "nothing is sent");
}

#[tokio::test]
async fn turning_an_account_off_ends_its_answer_and_keeps_everything_that_was_said() {
    let world = stocked();
    world.read(ANN, "e1", "one", 900);
    let helper = kept(&world, 1).await;
    let thread = world.chat(ANN).await;
    world
        .ask(ANN, &thread, "Who walked there?", vec![say(&["Mara did."])])
        .await;
    world
        .begin(ANN, &thread, "And then?", vec![say(&["She walked "]), Step::Hang])
        .await;
    world.script.reached.notified().await;

    turn(&world, "small", false);
    let ended = world.answered(ANN, &thread).await;
    let told = problem(&ended);
    assert_eq!(told["code"], NOT_OFFERED, "{ended}");
    assert!(
        ended.to_string().contains("doesn't offer this AI account any more"),
        "{ended}"
    );
    assert_eq!(world.count(OPEN), 0, "its receipt is closed");
    assert_eq!(world.requests(), 2);

    refused(&world, &thread, "Is she well?").await;
    let page = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    let messages = page["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 6, "{page}");
    assert_eq!(text_of(&messages[1]), "Mara did.");

    let other = world
        .ask_model("large", ANN, &thread, "Is she well?", vec![say(&["She is."])])
        .await;
    assert_eq!(text_of(&other), "She is.", "another account answers in the same chat");
    let shown = world.get(ANN, &path(&helper)).await;
    assert_eq!(shown["state"], "on", "helpers ask no AI and keep going");

    turn(&world, "small", true);
    let again = world.ask(ANN, &thread, "And now?", vec![say(&["She rests."])]).await;
    assert_eq!(text_of(&again), "She rests.");
}

#[tokio::test]
async fn a_lookup_after_the_switch_gets_nothing_from_the_book() {
    use wordperch_providers_api::turns::Turns as _;
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    world.begin(ANN, &thread, "Who walked there?", vec![Step::Hang]).await;
    world.script.reached.notified().await;
    turn(&world, "small", false);
    world.answered(ANN, &thread).await;
    let token = world.script.token.lock().unwrap().clone();
    let desk = super::super::super::super::ai_turns::Desk(std::sync::Arc::downgrade(&world.api));
    let lookup = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": {"name": "list_chapters", "arguments": {}}});
    assert_eq!(desk.answer(format!("Bearer {token}"), lookup.to_string()).await.0, 401);
}

fn may_use_ai(world: &World, reader: &str, may: bool) {
    let change = "INSERT INTO reader_permission(principal_id,intelligence,updated_at) VALUES(?1,?2,1)
         ON CONFLICT(principal_id) DO UPDATE SET intelligence=?2";
    world.db.execute(change, rusqlite::params![reader, may]).unwrap();
}

#[tokio::test]
async fn taking_ai_away_from_a_reader_ends_their_answer_and_keeps_the_chat() {
    let world = stocked();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    world
        .ask(ANN, &thread, "Who walked there?", vec![say(&["Mara did."])])
        .await;
    world
        .begin(ANN, &thread, "And then?", vec![say(&["She walked "]), Step::Hang])
        .await;
    world.script.reached.notified().await;

    may_use_ai(&world, ANN, false);
    let ended = world.answered(ANN, &thread).await;
    assert_eq!(problem(&ended)["code"], "permission_denied", "{ended}");
    assert!(ended.to_string().contains("AI is turned off for you"), "{ended}");
    assert_eq!(world.count(OPEN), 0, "its receipt is closed");
    let page = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    let messages = page["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 4, "{page}");
    assert_eq!(text_of(&messages[1]), "Mara did.");

    may_use_ai(&world, ANN, true);
    let again = world.ask(ANN, &thread, "And now?", vec![say(&["She rests."])]).await;
    assert_eq!(text_of(&again), "She rests.");
}

#[tokio::test]
async fn a_device_signed_out_elsewhere_hears_no_more_of_the_answer_that_goes_on() {
    let world = World::new();
    let thread = world.chat(ANN).await;
    let request = Request::builder()
        .uri("/api/v2/me/ai/tasks/events")
        .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(ANN)))
        .body(Body::empty())
        .unwrap();
    let feed = serve(&world.api, request, Route::Events { display: false })
        .await
        .unwrap();
    assert_eq!(feed.status(), 200);
    world.begin(ANN, &thread, "Who walked there?", vec![Step::Hang]).await;
    world.script.reached.notified().await;
    let signed_out = "DELETE FROM reader_session WHERE reader_id='r1'";
    assert_eq!(world.db.execute(signed_out, []).unwrap(), 1);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    turn(&world, "small", false);
    let heard = tokio::time::timeout(Duration::from_secs(10), to_bytes(feed.into_body(), usize::MAX)).await;
    let heard = heard.expect("the connection closes").unwrap();
    let heard = String::from_utf8_lossy(&heard);
    assert!(heard.contains("snapshot"), "{heard}");
    assert!(!heard.contains(NOT_OFFERED), "{heard}");
}

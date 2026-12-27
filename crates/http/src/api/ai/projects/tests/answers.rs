use axum::http::Method;
use serde_json::{Value, json};

use super::super::super::space::tests::script::{Step, keep, say};
use super::super::super::space::tests::world::{ANN, BOOK, OTHER_BOOK, World, citations};
use super::{ROAD, both, chat_in, moved, page};

fn origins<'a>(message: &'a Value, origin: &str) -> Vec<&'a Value> {
    let parts = message["parts"].as_array().unwrap().iter();
    parts.filter(|part| part["origin"] == origin).collect()
}

#[tokio::test]
async fn an_answer_draws_on_other_chats_and_books_and_links_them() {
    let world = World::new();
    let project = both(&world).await;
    let lantern = chat_in(&world, &project, Some(BOOK)).await;
    world
        .ask(
            ANN,
            &lantern,
            "Who built the road?",
            vec![keep(ROAD), say(&["Nobody knows."])],
        )
        .await;
    let across = chat_in(&world, &project, None).await;
    let steps = vec![
        Step::Call("list_chats", json!({})),
        Step::Call("search_book", json!({"book_id": OTHER_BOOK, "query": "lantern"})),
        say(&["As we said [c1], nobody knows."]),
    ];
    let answer = world.ask(ANN, &across, "What about the road?", steps).await;
    let chats = citations(&answer);
    assert_eq!(chats.len(), 1, "{answer}");
    assert_eq!(
        (&chats[0]["thread"], &chats[0]["label"]),
        (&json!(lantern), &json!("Who built the road?"))
    );
    let books = origins(&answer, "book");
    assert_eq!(books.len(), 1, "only the book that was looked in: {answer}");
    assert_eq!(books[0]["book"], OTHER_BOOK);
    let known = world.known().unwrap();
    assert!(known.contains(ROAD), "{known}");
}

#[tokio::test]
async fn the_model_is_told_the_goal_and_each_book_by_its_id() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let body = json!({"name": "Rivers", "goal": "Find what the two share.", "books": [BOOK, OTHER_BOOK]});
    let (_, made) = super::made(&world, ANN, body).await;
    let thread = chat_in(&world, made["id"].as_str().unwrap(), None).await;
    world
        .ask(ANN, &thread, "Where do I start?", vec![say(&["Here."])])
        .await;
    let asked = world.script.asked.lock().unwrap().last().unwrap().clone();
    for words in ["Rivers", "Find what the two share.", BOOK, OTHER_BOOK] {
        assert!(asked.whole.contains(words), "{words}: {}", asked.whole);
    }
    for tool in ["search_book", "read_chat", "remember"] {
        assert!(asked.names.iter().any(|name| name == tool), "{tool}: {:?}", asked.names);
    }
}

#[tokio::test]
async fn a_book_outside_the_project_and_its_chats_stay_out() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    world.read(ANN, "e2", "one", 900);
    let outside = world.chat_about(ANN, Some(OTHER_BOOK)).await;
    world
        .ask(ANN, &outside, "The ferry?", vec![say(&["It is slow."])])
        .await;
    let project = super::project(&world, &[BOOK]).await;
    let inside = chat_in(&world, &project, None).await;
    let steps = vec![
        Step::Call("search_book", json!({"book_id": OTHER_BOOK, "query": "lantern"})),
        Step::Call("search_book", json!({"query": "lantern"})),
        Step::Call("list_chats", json!({})),
        Step::Call("search_chats", json!({"query": "slow"})),
    ];
    world.ask(ANN, &inside, "The ferry?", steps).await;
    let told = world.script.told.lock().unwrap().clone();
    assert_eq!(told[0]["error"], "book_not_in_project", "{told:?}");
    assert_eq!(told[1]["error"], "book_not_in_project", "{told:?}");
    assert_eq!(told[2]["chats"], json!([]), "{told:?}");
    assert!(!told[3].to_string().contains("It is slow"), "{told:?}");
}

#[tokio::test]
async fn the_step_shown_names_the_book_and_not_its_id() {
    let world = World::new();
    let project = both(&world).await;
    let thread = chat_in(&world, &project, None).await;
    let steps = vec![Step::Call("search_book", json!({"book_id": BOOK, "query": "lantern"}))];
    let answer = world.ask(ANN, &thread, "The lantern?", steps).await;
    let parts = answer["parts"].as_array().unwrap();
    let step = parts.iter().find(|part| part["type"] == "tool_call").unwrap();
    let title = page(&world, &project).await["project"]["books"][0]["title"].clone();
    assert!(
        step["label"].as_str().unwrap().contains(title.as_str().unwrap()),
        "{step}"
    );
    assert!(!step.to_string().contains(BOOK), "{step}");
}

#[tokio::test]
async fn a_book_page_and_a_project_never_answer_from_each_other() {
    let world = World::new();
    let project = both(&world).await;
    let thread = world.chat(ANN).await;
    world
        .ask(ANN, &thread, "Who built the road?", vec![say(&["Nobody knows."])])
        .await;
    assert_eq!(moved(&world, &thread, &project).await.0, 200);
    assert_eq!(world.told(ANN, "list_chats", json!({})).await["chats"], json!([]));
    let inside = chat_in(&world, &project, None).await;
    world
        .ask(ANN, &inside, "The road?", vec![Step::Call("list_chats", json!({}))])
        .await;
    assert_eq!(world.last_told()["chats"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_recap_or_quiz_is_not_started_in_a_project() {
    let world = World::new();
    let project = both(&world).await;
    for mode in ["recap", "quiz"] {
        let body = json!({"mode": mode, "book": BOOK, "project": project});
        let (status, told) = world.send(ANN, Method::POST, "me/ai/threads", Some(&body)).await;
        assert_eq!((status, &told["code"]), (422, &json!("invalid_ai_thread")), "{mode}");
    }
}

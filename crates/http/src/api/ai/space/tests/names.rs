use axum::http::Method;
use rusqlite::params;
use serde_json::{Value, json};

use super::script::{Step, say};
use super::world::{ANN, BOOK, World, text_of};

const PEOPLE: &str = "Who’s who so far? Just the people I’ve met.";

fn legacy(world: &World, id: &str, question: &str, answer: &str) {
    world.old_chat(ANN, id, question, answer);
    world
        .db
        .execute("UPDATE ai_thread SET title='The Lantern' WHERE id=?", [id])
        .unwrap();
}

fn parts(world: &World, id: &str, parts: &Value, text: &str) {
    world
        .db
        .execute(
            "UPDATE ai_message SET parts=?1, text=?2 WHERE id=?3||'-2'",
            params![parts.to_string(), text, id],
        )
        .unwrap();
}

async fn listed(world: &World, id: &str) -> (String, String) {
    let list = world.get(ANN, "me/ai/threads").await;
    let row = list["threads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap();
    let words = |name: &str| row[name].as_str().unwrap().to_owned();
    (words("title"), words("preview"))
}

async fn rename(world: &World, id: &str, title: &str) {
    let path = format!("me/ai/threads/{id}");
    let (status, changed) = world
        .send(ANN, Method::PATCH, &path, Some(&json!({"title": title})))
        .await;
    assert_eq!((status, &changed["title"]), (200, &json!(title)));
}

#[tokio::test]
async fn chats_named_after_their_book_are_named_by_what_was_asked() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    legacy(&world, "a", PEOPLE, "Mara and Jory.");
    legacy(&world, "b", PEOPLE, "Mara, Jory and Vane.");
    legacy(&world, "c", "Hey, so who rang the bell?", "Jory did.");
    world.old_chat(ANN, "d", "Hey, so who lit the lamp?", "Mara did.");
    assert_eq!(listed(&world, "a").await.0, "Who’s who so far?");
    assert_eq!(listed(&world, "b").await.0, "Who’s who so far? (2)");
    assert_eq!(listed(&world, "c").await.0, "Who rang the bell?");
    assert_eq!(listed(&world, "d").await.0, "Who lit the lamp?");
    let opened = world.get(ANN, "me/ai/threads/b").await;
    assert_eq!(opened["thread"]["title"], "Who’s who so far? (2)");
    let told = world.told(ANN, "list_chats", json!({})).await;
    let titles: Vec<&Value> = told["chats"].as_array().unwrap().iter().map(|c| &c["title"]).collect();
    assert!(
        titles.contains(&&json!("Who rang the bell?")) && !titles.contains(&&json!("The Lantern")),
        "{told}"
    );
}

#[tokio::test]
async fn a_name_the_reader_chose_is_kept_even_when_it_is_the_books() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    for (id, title) in [
        ("a", "The Lantern"),
        ("b", PEOPLE),
        ("c", "New conversation"),
        ("d", "My people"),
    ] {
        legacy(&world, id, PEOPLE, "Mara and Jory.");
        rename(&world, id, title).await;
        assert_eq!(listed(&world, id).await.0, title);
        world.ask(ANN, id, "And who came next?", vec![say(&["Vane."])]).await;
        assert_eq!(listed(&world, id).await.0, title);
    }
    let thread = world.chat(ANN).await;
    rename(&world, &thread, "New conversation").await;
    world.ask(ANN, &thread, "Who came next?", vec![say(&["Vane."])]).await;
    assert_eq!(listed(&world, &thread).await.0, "New conversation");
}

#[tokio::test]
async fn a_greeting_waits_for_a_question_to_name_the_chat() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    let thread = world.chat(ANN).await;
    assert_eq!(listed(&world, &thread).await, ("New conversation".into(), "Ask".into()));
    world.ask(ANN, &thread, "Hello", vec![say(&["Hi."])]).await;
    assert_eq!(listed(&world, &thread).await.0, "Hello");
    world
        .ask(ANN, &thread, "Okay, what is the lantern for?", vec![say(&["Light."])])
        .await;
    assert_eq!(listed(&world, &thread).await.0, "What is the lantern for?");
}

#[tokio::test]
async fn a_passage_names_its_chat_only_where_the_reader_has_read_it() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    let thread = world.chat(ANN).await;
    let ask = |quote: &str| json!([{"kind": "selection", "label": "Page", "book": BOOK, "quote": quote}]);
    let late = ask("Secret 60: Mara lost the lantern to Corvane.");
    world
        .ask_with(ANN, &thread, "Explain this passage", late, vec![say(&["A loss."])])
        .await;
    assert_eq!(listed(&world, &thread).await.0, "Explain this passage");
    let list = world.get(ANN, "me/ai/threads").await;
    assert!(!list.to_string().contains("Corvane"), "{list}");
    world.read(ANN, "e1", "one", 4_000);
    world.read(ANN, "e1", "two", 3_000);
    world.read(ANN, "e1", "three", 3_000);
    assert_eq!(
        listed(&world, &thread).await.0,
        "“Secret 60: Mara lost the lantern to…”"
    );
}

#[tokio::test]
async fn a_name_from_a_later_question_stays_out_of_sight() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    let thread = world.chat(ANN).await;
    world.ask(ANN, &thread, "Hello", vec![say(&["Hi."])]).await;
    world.read(ANN, "e1", "one", 4_000);
    world.read(ANN, "e1", "two", 3_000);
    world.read(ANN, "e1", "three", 1_500);
    world
        .ask(
            ANN,
            &thread,
            "Why did Corvane take the lantern?",
            vec![say(&["Greed."])],
        )
        .await;
    assert_eq!(listed(&world, &thread).await.0, "Why did Corvane take the lantern?");
    world.open_at(ANN, "e1", "one", 1_000);
    let list = world.get(ANN, "me/ai/threads").await;
    assert!(!list.to_string().contains("Corvane"), "{list}");
}

#[tokio::test]
async fn a_name_from_a_forgotten_question_isnt_told_to_a_model() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    legacy(&world, "a", "Hello", "Hi.");
    world
        .ask(ANN, "a", "Is Vane my secret worry?", vec![say(&["Maybe."])])
        .await;
    assert_eq!(listed(&world, "a").await.0, "Is Vane my secret worry?");
    world
        .db
        .execute("UPDATE ai_message SET kept_out=1 WHERE text LIKE '%secret worry%'", [])
        .unwrap();
    let told = world.told(ANN, "list_chats", json!({})).await;
    assert_eq!(told["chats"][0]["title"], Value::Null, "{told}");
    assert!(!told.to_string().contains("secret worry"), "{told}");
}

#[tokio::test]
async fn a_preview_is_never_data_or_an_error() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    let problem = json!({"type": "problem", "code": "server_error", "message": "It broke.", "retryable": true});
    let eggs = r#"{"cook":{"title":"Scrambled Eggs","serves":3}}"#;
    for (id, written, text, line) in [
        ("failed", json!([problem]), "It broke.", "Ask · No answer yet"),
        (
            "partly",
            json!([{"type": "text", "text": "Mara went"}, problem]),
            "Mara went\nIt broke.",
            "Ask · Mara went",
        ),
        (
            "data",
            json!([{"type": "text", "text": eggs}]),
            eggs,
            "Ask · Scrambled Eggs",
        ),
        (
            "card",
            json!([{"type": "card", "kind": "picture", "data": {"title": "The old road"}}]),
            "",
            "Ask · The old road",
        ),
        (
            "drawn",
            json!([{"type": "openui", "program": "root = Card()"}]),
            "",
            "Ask · A picture card",
        ),
        ("silent", json!([]), "", "Ask · No answer yet"),
    ] {
        legacy(&world, id, "Who?", "An older last line");
        parts(&world, id, &written, text);
        assert_eq!(listed(&world, id).await.1, line, "{id}");
    }
    let thread = world.chat(ANN).await;
    world.ask(ANN, &thread, "Who rang?", vec![Step::Nothing]).await;
    assert_eq!(listed(&world, &thread).await.1, "Ask · No answer yet");
}

#[tokio::test]
async fn a_chat_saved_with_an_openui_card_opens_with_everything_it_had() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    let program = "root = Stack([Summary(), Trail()])";
    let answer = json!({"question": "Who rang?", "title": "The bell", "facts": ["Jory rang it."], "openUi": program, "components": ["Summary", "Trail"]});
    let saved = json!([
        {"type": "text", "text": "The bell\n• Jory rang it."},
        {"type": "openui", "program": program, "components": ["Summary", "Trail"]},
        {"type": "citation", "label": "Chapter 1", "chapter": 1, "quote": "Mara walked past the stones", "href": "one", "start": 8, "end": 35, "n": null},
        {"type": "card", "kind": "ask", "data": answer},
    ]);
    legacy(&world, "a", "Who rang?", "The bell");
    parts(&world, "a", &saved, "The bell\n• Jory rang it.");
    let opened = world.get(ANN, "me/ai/threads/a").await;
    assert_eq!(opened["messages"][1]["parts"], saved, "{opened}");
    let steps = vec![
        Step::Call("list_chats", json!({})),
        Step::Call("read_chat", json!({"chat": "c1", "message": 2})),
        say(&["Jory did."]),
    ];
    let other = world.chat(ANN).await;
    world.ask(ANN, &other, "Did we talk about this?", steps).await;
    let told = world.last_told();
    assert!(told.to_string().contains("Jory rang it."), "{told}");
    let next = world.ask(ANN, "a", "Why?", vec![say(&["To warn them."])]).await;
    assert!(text_of(&next).contains("To warn them."), "{next}");
}

#[tokio::test]
async fn naming_a_chat_asks_no_model() {
    let world = World::new();
    world.read(ANN, "e1", "one", 4_000);
    legacy(&world, "a", PEOPLE, "Mara and Jory.");
    world.old_chat(ANN, "b", "Hey, so who lit the lamp?", "Mara did.");
    assert_eq!(listed(&world, "a").await.0, "Who’s who so far?");
    assert_eq!(listed(&world, "b").await.0, "Who lit the lamp?");
    assert_eq!(world.requests(), 0, "older chats are named from what was asked");
    let thread = world.chat(ANN).await;
    world
        .ask(ANN, &thread, "Hey, so who rang the bell?", vec![say(&["Jory did."])])
        .await;
    assert_eq!(listed(&world, &thread).await.0, "Who rang the bell?");
    assert_eq!(world.requests(), 1, "only the question itself reaches the model");
}

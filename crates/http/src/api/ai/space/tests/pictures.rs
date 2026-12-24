use serde_json::{Value, json};

use super::script::{Step, keep, say};
use super::world::{ANN, World};

fn ties(picture: &str) -> Step {
    Step::Call(
        "show",
        json!({"picture": picture, "kind": "ties", "focus": "Mara", "nodes": [{"name": "Mara"}, {"name": "the lantern"}],
            "links": [{"from": "Mara", "to": "the lantern", "label": "carries it"}]}),
    )
}

fn kinds(message: &Value) -> Vec<&str> {
    let parts = message["parts"].as_array().unwrap();
    let kinds = parts.iter().filter_map(|part| part["type"].as_str());
    kinds.filter(|kind| ["text", "card"].contains(kind)).collect()
}

#[tokio::test]
async fn a_typed_answer_holds_its_picture_where_the_key_stood() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    let events = world.follow(ANN);
    let steps = vec![
        ties("web"),
        say(&[
            "Mara carries the lantern.\n\n[",
            "p",
            "1]\n\nNobody else",
            " does. [p7]",
        ]),
    ];
    let answer = world.ask(ANN, &thread, "Who has the lantern?", steps).await;
    let told = world.script.told.lock().unwrap().clone();
    assert!(told[0].to_string().contains("[p1]"), "{told:?}");
    assert_eq!(kinds(&answer), ["text", "card", "text"], "{answer}");
    let whole = answer.to_string();
    assert!(!whole.contains("[p1]") && !whole.contains("[p7]"), "{whole}");
    let live: String = events
        .await
        .iter()
        .filter(|event| event["type"] == "text")
        .filter_map(|event| event["delta"].as_str())
        .collect();
    assert!(live.contains("Mara carries") && !live.contains("p1"), "{live}");
}

#[tokio::test]
async fn a_chat_that_can_draw_keeps_its_other_tools() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    let steps = vec![keep("Likes the lantern."), say(&["Noted."])];
    let answer = world.ask(ANN, &thread, "I like the lantern.", steps).await;
    let names = world.script.asked.lock().unwrap()[0].names.clone();
    for name in ["show", "remember", "search_book"] {
        assert!(names.iter().any(|offered| offered == name), "{name} in {names:?}");
    }
    assert_eq!(kinds(&answer), ["text"], "{answer}");
}

#[tokio::test]
async fn a_chat_without_a_book_offers_no_picture() {
    let world = World::new();
    let thread = world.chat_about(ANN, None).await;
    world.ask(ANN, &thread, "Hello", vec![say(&["Hello."])]).await;
    let names = world.script.asked.lock().unwrap()[0].names.clone();
    assert!(!names.iter().any(|offered| offered == "show"), "{names:?}");
}

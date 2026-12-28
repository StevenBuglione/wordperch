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
    let mut parts = answer["parts"].as_array().unwrap().iter();
    let step = parts.find(|part| part["type"] == "tool_call").unwrap();
    assert_eq!(
        (&step["label"], &step["result"]),
        (&json!("Drew a picture"), &Value::Null)
    );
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

#[tokio::test]
async fn a_refused_picture_can_be_drawn_again_in_the_same_answer_and_else_the_words_stand_alone() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let quoting = |quote: &str| Step::Call("show", json!({"picture": "line", "kind": "passage", "quote": quote}));
    let thread = world.chat(ANN).await;
    let steps = vec![
        quoting("The moon fell into the sea at noon"),
        ties("web"),
        say(&["Mara does.\n\n[p1]"]),
    ];
    let answer = world.ask(ANN, &thread, "Who has the lantern?", steps).await;
    assert_eq!(kinds(&answer), ["text", "card"], "{answer}");
    let told = world.script.told.lock().unwrap().clone();
    assert!(
        told[0].to_string().contains("exact") && told[1].to_string().contains("[p1]"),
        "{told:?}"
    );
    let steps = vec![
        quoting("The moon fell into the sea at noon"),
        quoting("today Jory Vale rang the ferry bell"),
        say(&["Mara does.\n\n[p1]"]),
    ];
    let answer = world.ask(ANN, &thread, "And now?", steps).await;
    assert_eq!(kinds(&answer), ["text"], "{answer}");
    let whole = answer.to_string();
    assert!(
        !whole.contains("[p1]") && !whole.contains("moon") && !whole.contains("Jory"),
        "{whole}"
    );
}

#[tokio::test]
async fn the_next_account_and_the_first_one_again_read_what_a_picture_showed() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    let steps = vec![ties("web"), say(&["Look.\n\n[p1]"])];
    world
        .ask_model("small", ANN, &thread, "Who has the lantern?", steps)
        .await;
    let other = json!({"picture": "way", "kind": "ties", "nodes": [{"name": "Mara"}, {"name": "the stones"}],
        "links": [{"from": "Mara", "to": "the stones", "label": "walks past them"}]});
    let steps = vec![Step::Call("show", other), say(&["Here.\n\n[p1]"])];
    world.ask_model("large", ANN, &thread, "Where is she?", steps).await;
    world
        .ask_model("small", ANN, &thread, "Thanks", vec![say(&["Yes."])])
        .await;
    let asked = world.script.asked.lock().unwrap().clone();
    let first = "[Showed a picture: Mara and the lantern: carries it.]";
    assert!(asked[1].earlier.iter().any(|turn| turn.contains(first)), "{asked:?}");
    let last = &asked[2].earlier;
    assert!(last.iter().any(|turn| turn.contains(first)), "{last:?}");
    let second = "[Showed a picture: Mara and the stones: walks past them.]";
    assert!(last.iter().any(|turn| turn.contains(second)), "{last:?}");
}

#[tokio::test]
async fn a_chat_is_found_by_what_its_picture_shows() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    world
        .ask(ANN, &thread, "Who has it?", vec![ties("web"), say(&["Look.\n\n[p1]"])])
        .await;
    let list = world.get(ANN, "me/ai/threads?q=carries%20it").await;
    let found = list["threads"].as_array().unwrap();
    assert_eq!((found.len(), &found[0]["id"]), (1, &json!(thread)), "{list}");
    assert_eq!(found[0]["match"], "Mara and the lantern: carries it.");
    assert_eq!(world.get(ANN, "me/ai/threads?q=agent-web").await["threads"], json!([]));
}

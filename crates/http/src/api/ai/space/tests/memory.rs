use axum::http::Method;
use serde_json::{Value, json};

use super::script::{Step, keep, say};
use super::world::{ANN, BOOK, World};

const THEORY: &str = "Suspects Mara hid the lantern herself.";

async fn taught(world: &World, sentence: &str) -> String {
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    world
        .ask(
            ANN,
            &thread,
            "Could it have been Mara?",
            vec![keep(sentence), say(&["It could."])],
        )
        .await;
    thread
}

async fn known(world: &World) -> Vec<Value> {
    world.space(ANN).await["known"].as_array().unwrap().clone()
}

fn error(told: &Value) -> &str {
    told["error"].as_str().unwrap_or_default()
}

#[tokio::test]
async fn an_answer_keeps_a_sentence_with_its_source_and_no_extra_request() {
    let world = World::new();
    let thread = taught(&world, THEORY).await;
    assert_eq!(world.requests(), 1, "learning asks no model anything");
    let items = known(&world).await;
    assert_eq!(
        (items.len(), &items[0]["text"], &items[0]["kind"]),
        (1, &json!(THEORY), &json!("view"))
    );
    assert_eq!(items[0]["byReader"], false);
    let source = &items[0]["sources"][0];
    let question = world.get(ANN, &format!("me/ai/threads/{thread}")).await["messages"][0]["id"].clone();
    assert_eq!((&source["thread"], &source["message"]), (&json!(thread), &question));
    assert_eq!(source["title"], "Could it have been Mara?");
    let next = world.chat(ANN).await;
    world.ask(ANN, &next, "Where was I?", vec![say(&["Here."])]).await;
    assert!(
        world
            .known()
            .unwrap()
            .contains(&format!("- k1 (view): \"{THEORY}\" [c1]")),
        "{:?}",
        world.known()
    );
    assert_eq!(world.requests(), 2);
    assert_eq!(
        world.count("SELECT count(*) FROM ai_operation"),
        2,
        "one receipt for each question"
    );
}

#[tokio::test]
async fn an_answer_keeps_two_plain_sentences_at_most() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    let thread = world.chat(ANN).await;
    let long = "Thinks the lantern matters. ".repeat(12);
    let steps = vec![
        keep("Hm."),
        keep(&long),
        keep("The password is hunter2, keep it for later."),
        keep("Reach the reader at ann@example.test about the ferry."),
        Step::Call(
            "remember",
            json!({"text": "Likes the ferry scenes most.", "kind": "secret"}),
        ),
        keep("Likes the ferry scenes most."),
        keep("Wonders who built the stone road."),
        keep("Thinks Corvane is telling the truth."),
    ];
    world.ask(ANN, &thread, "What do you make of it?", steps).await;
    let told = world.script.told.lock().unwrap().clone();
    let refused: Vec<bool> = told.iter().map(|told| told["kept"] != true).collect();
    assert_eq!(refused, [true, true, true, true, true, false, false, true], "{told:?}");
    assert_eq!(error(&told[7]), "memory_enough");
    assert_eq!(known(&world).await.len(), 2);
}

#[tokio::test]
async fn the_same_thing_again_is_one_item_and_the_newest_correction_wins() {
    let world = World::new();
    taught(&world, THEORY).await;
    taught(&world, "suspects Mara hid the lantern herself").await;
    let items = known(&world).await;
    assert_eq!(
        (items.len(), items[0]["sources"].as_array().unwrap().len()),
        (1, 2),
        "{items:?}"
    );
    let thread = world.chat(ANN).await;
    let newer = "Now thinks Corvane took the lantern.";
    let change = json!({"text": newer, "kind": "view", "replaces": "k1"});
    world
        .ask(ANN, &thread, "Or was it Corvane?", vec![Step::Call("remember", change)])
        .await;
    let items = known(&world).await;
    assert_eq!((items.len(), &items[0]["text"]), (1, &json!(newer)));
    let missing = json!({"text": "Likes the bells of the ferry.", "kind": "view", "replaces": "k9"});
    assert_eq!(error(&world.told(ANN, "remember", missing).await), "memory_not_found");
}

#[tokio::test]
async fn a_book_holds_a_hundred_items_and_drops_the_oldest_a_model_kept() {
    let world = World::new();
    taught(&world, THEORY).await;
    world.many_items(ANN, 99);
    assert_eq!(known(&world).await.len(), 100);
    taught(&world, "Wonders who built the stone road.").await;
    let items = known(&world).await;
    assert_eq!(items.len(), 100);
    assert_eq!(items[0]["text"], "Wonders who built the stone road.");
    world.db.execute("UPDATE ai_memory SET by_reader=1", []).unwrap();
    let told = world
        .told(
            ANN,
            "remember",
            json!({"text": "Thinks Corvane is honest.", "kind": "view"}),
        )
        .await;
    assert_eq!(error(&told), "memory_full", "the reader's own words are never dropped");
}

#[tokio::test]
async fn the_readers_own_words_win() {
    let world = World::new();
    taught(&world, THEORY).await;
    let id = known(&world).await[0]["id"].as_str().unwrap().to_owned();
    let path = format!("me/ai/known/{id}");
    let own = "I only wondered whether Mara hid it.";
    let (status, item) = world.send(ANN, Method::PATCH, &path, Some(&json!({"text": own}))).await;
    assert_eq!(
        (status, &item["text"], &item["byReader"]),
        (200, &json!(own), &json!(true)),
        "{item}"
    );
    for bad in ["", "ab", "two\nlines of words", &"long ".repeat(60)] {
        let (status, _) = world.send(ANN, Method::PATCH, &path, Some(&json!({"text": bad}))).await;
        assert_eq!(status, 422, "{bad:?}");
    }
    taught(&world, THEORY).await;
    let thread = world.chat(ANN).await;
    let change = json!({"text": "Is certain that Corvane did it.", "kind": "view", "replaces": "k1"});
    world
        .ask(ANN, &thread, "Was it Corvane?", vec![Step::Call("remember", change)])
        .await;
    assert_eq!(error(&world.last_told()), "memory_readers_words");
    assert!(
        world.known().unwrap().contains("in the reader's own words"),
        "{:?}",
        world.known()
    );
    let items = known(&world).await;
    assert_eq!((items.len(), &items[0]["text"]), (1, &json!(own)), "{items:?}");
}

#[tokio::test]
async fn a_forgotten_item_is_never_used_or_learned_again_from_its_source() {
    let world = World::new();
    let thread = taught(&world, THEORY).await;
    let echo = world.chat(ANN).await;
    world
        .ask(
            ANN,
            &echo,
            "What do I think?",
            vec![say(&["You suspect Mara hid the lantern herself."])],
        )
        .await;
    let id = known(&world).await[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        world
            .send(ANN, Method::DELETE, &format!("me/ai/known/{id}"), None)
            .await
            .0,
        204
    );
    assert_eq!(
        world
            .send(ANN, Method::DELETE, &format!("me/ai/known/{id}"), None)
            .await
            .0,
        404
    );
    assert_eq!(known(&world).await, Vec::<Value>::new());
    let next = world.chat(ANN).await;
    let steps = vec![
        Step::Call("list_chats", json!({})),
        Step::Call("search_chats", json!({"query": "Mara"})),
        Step::Call("search_chats", json!({"query": "suspect"})),
    ];
    world.ask(ANN, &next, "Where was I?", steps).await;
    let block = world.known().unwrap_or_default();
    assert!(!block.contains("Mara") && !block.contains("suspect"), "{block}");
    for told in world.script.told.lock().unwrap().iter() {
        assert!(!told.to_string().contains("Mara"), "{told}");
    }
    world.ask(ANN, &thread, "And now?", vec![keep(THEORY)]).await;
    assert_eq!(error(&world.last_told()), "memory_forgotten");
    let page = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    assert_eq!(
        page["messages"].as_array().unwrap().len(),
        4,
        "the reader still has the whole chat"
    );
}

#[tokio::test]
async fn forgetting_a_book_starts_it_afresh() {
    let world = World::new();
    taught(&world, THEORY).await;
    let path = format!("me/ai/books/{BOOK}/known");
    assert_eq!(world.send(ANN, Method::DELETE, &path, None).await.0, 204);
    let page = world.space(ANN).await;
    assert_eq!(
        (&page["known"], &page["chatCount"]),
        (&json!([]), &json!(1)),
        "the chats stay"
    );
    let next = world.chat(ANN).await;
    let steps = vec![
        Step::Call("list_chats", json!({})),
        keep("Likes the ferry scenes most."),
    ];
    world.ask(ANN, &next, "Where was I?", steps).await;
    assert_eq!(world.known(), None);
    assert_eq!(world.script.told.lock().unwrap()[0]["chats"], json!([]));
    assert_eq!(known(&world).await.len(), 1, "a new chat is learned from as before");
}

#[tokio::test]
async fn deleting_a_chat_removes_what_only_it_taught() {
    let world = World::new();
    let first = taught(&world, THEORY).await;
    taught(&world, THEORY).await;
    let third = taught(&world, "Wonders who built the stone road.").await;
    assert_eq!(known(&world).await.len(), 2);
    for thread in [&first, &third] {
        assert_eq!(
            world
                .send(ANN, Method::DELETE, &format!("me/ai/threads/{thread}"), None)
                .await
                .0,
            204
        );
    }
    let items = known(&world).await;
    assert_eq!(
        (items.len(), &items[0]["text"]),
        (1, &json!(THEORY)),
        "another chat taught it too"
    );
    assert_eq!(items[0]["sources"].as_array().unwrap().len(), 1);
    assert_eq!(world.count("SELECT count(*) FROM ai_place WHERE subject='item'"), 1);
}

use serde_json::{Value, json};

use super::script::{Step, say};
use super::world::{ANN, BOOK, World};

const NEW: &str = "write_page";

fn new_page() -> Value {
    json!({"title": "Mara", "kind": "person", "lines": [
        {"kind": "heading", "text": "What we know"},
        {"text": "Mara walked past the stones."},
    ]})
}

async fn pages(world: &World) -> Vec<Value> {
    let listed = world.get(ANN, "me/notebook/pages").await;
    listed["pages"].as_array().unwrap().clone()
}

async fn asked(world: &World, thread: &str, text: &str, tool: &'static str, arguments: Value) -> Value {
    let steps = vec![Step::Call(tool, arguments), say(&["All right."])];
    world.ask(ANN, thread, text, steps).await;
    world.last_told()
}

#[tokio::test]
async fn a_typed_request_writes_links_and_undoes_pages() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    let thread = world.chat(ANN).await;
    let mara = asked(&world, &thread, "Make a page about Mara.", NEW, new_page()).await;
    assert_eq!(mara["done"], true, "{mara}");
    let kept = pages(&world).await;
    assert_eq!((&kept[0]["title"], &kept[0]["book"]), (&json!("Mara"), &json!(BOOK)));
    let stones = json!({"title": "The stones", "lines": [{"text": "Where Mara walked."}]});
    asked(&world, &thread, "Write a page about the stones too.", NEW, stones).await;

    let listed = asked(&world, &thread, "Which pages do I have?", "list_pages", json!({})).await;
    let key = |title: &str| {
        let all = listed["pages"].as_array().unwrap();
        all.iter().find(|page| page["title"] == title).unwrap()["page"].clone()
    };
    let link = json!({"page": key("The stones"), "to": key("Mara")});
    let steps = vec![
        Step::Call("list_pages", json!({})),
        Step::Call("link_pages", link),
        say(&["Linked."]),
    ];
    world.ask(ANN, &thread, "Link the stones to Mara.", steps).await;
    assert_eq!(world.last_told()["done"], true, "{}", world.last_told());
    let stones = pages(&world)
        .await
        .into_iter()
        .find(|page| page["title"] == "The stones");
    let path = format!("me/notebook/pages/{}", stones.unwrap()["id"].as_str().unwrap());
    assert_eq!(world.get(ANN, &path).await["links"][0]["title"], "Mara");

    let undone = asked(&world, &thread, "Undo that.", "undo_page_change", json!({})).await;
    assert_eq!(undone["undone"], true, "{undone}");
    assert_eq!(world.get(ANN, &path).await["links"], json!([]));
}

#[tokio::test]
async fn a_page_is_written_only_when_the_readers_own_message_asks() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    let thread = world.chat(ANN).await;
    let refused = asked(&world, &thread, "Who is Mara?", NEW, new_page()).await;
    assert_eq!(refused["error"], "notebook_not_asked", "{refused}");
    assert_eq!(pages(&world).await, Vec::<Value>::new());

    let steps = vec![say(&["Shall it be about her walk, or all of her?"])];
    world.ask(ANN, &thread, "Make a page about Mara.", steps).await;
    let told = asked(&world, &thread, "All of her.", NEW, new_page()).await;
    assert_eq!(told["done"], true, "an answer to the agent's own question: {told}");
}

#[tokio::test]
async fn a_private_books_pages_are_not_there_for_the_agent() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    let thread = world.chat(ANN).await;
    asked(&world, &thread, "Make a page about Mara.", NEW, new_page()).await;
    world
        .db
        .execute(
            "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)",
            [ANN, BOOK],
        )
        .unwrap();
    let open = world.chat_about(ANN, None).await;
    let listed = asked(&world, &open, "Which pages do I have?", "list_pages", json!({})).await;
    assert_eq!(listed["pages"], json!([]), "{listed}");
}

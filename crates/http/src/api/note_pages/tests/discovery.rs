use axum::http::Method;
use serde_json::{Value, json};
use wordperch_contract::types::{NotePage, NotePageHistory};

use super::super::super::ai::space::tests::script::say;
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, World};
use super::super::super::export;
use super::desk::{PAGES, get, page, post, send, words};
use crate::Tested;

#[tokio::test]
async fn a_picture_kept_from_a_chat_outlives_it_with_its_source_and_its_earlier_version() {
    let world = World::new();
    let chat = world.chat(ANN).await;
    world.ask(ANN, &chat, "Who keeps the key?", vec![say(&["Jory."])]).await;
    let drawn = |plain: &str, source: &str| {
        json!({"surface": "key", "plain": plain, "source": source, "chapter": 2,
            "quote": "The lantern swung.", "messages": []})
    };
    let source =
        json!([{"kind": "passage", "book": BOOK, "chapter": 2, "edition": "e1", "href": "two", "start": 3, "end": 21}]);
    let picture = json!({"id": "p", "kind": "picture", "text": "Jory keeps the key.",
        "fields": drawn("Jory keeps the key.", "quoted"), "sources": source});
    post(
        &world,
        ANN,
        PAGES,
        &page("page-key", Some(BOOK), &[words("b", "One."), picture]),
    )
    .await;
    let path = format!("{PAGES}/page-key");

    let asked = json!([{"kind": "note", "label": "Picture on About page-key", "book": BOOK,
        "quote": "Jory keeps the key.", "locator": "page-key/p"}]);
    let again = world.chat(ANN).await;
    world
        .ask_with(
            ANN,
            &again,
            "What if Mara had it?",
            asked,
            vec![say(&["Then she could leave."])],
        )
        .await;
    let sent = world.script.asked.lock().unwrap().last().unwrap().whole.clone();
    assert!(
        sent.contains("Picture on About page-key") && sent.contains("Jory keeps the key."),
        "{sent}"
    );
    let kept = world.get(ANN, &format!("me/ai/threads/{again}")).await;
    assert_eq!(kept["messages"][0]["context"][0]["locator"], "page-key/p");

    let redrawn = json!({"operationId": "redraw-one", "revision": 1, "operations": [{"type": "change", "block": "p",
        "text": "Mara keeps the key.", "fields": drawn("Mara keeps the key.", "whatif"), "sources": source}]});
    post(&world, ANN, &format!("{path}/changes"), &redrawn).await;
    for chat in [chat, again] {
        let thread = format!("me/ai/threads/{chat}");
        assert_eq!(world.send(ANN, Method::DELETE, &thread, None).await.0, 204);
    }

    let read: NotePage = get(&world, ANN, &path).await;
    let block = &read.blocks[1];
    let fields = block.fields.as_ref().unwrap();
    assert_eq!(
        (block.text.as_str(), &fields["source"]),
        ("Mara keeps the key.", &json!("whatif"))
    );
    let cited = &block.sources.as_ref().unwrap()[0];
    assert_eq!(
        (cited.book.as_deref(), cited.href.as_deref(), cited.chapter),
        (Some(BOOK), Some("two"), Some(2))
    );
    assert_eq!(send(&world, BOB, Method::GET, &path, None).await.0, 404);

    let options = serde_json::from_value(json!({})).unwrap();
    let file = export::exported::<Tested>(&world.db, ANN, "Ann", 1_772_625_600, &options).unwrap();
    let files = wordperch_core::zip::read(&file.bytes).unwrap();
    let told = |name: &str| {
        let found = files.iter().find(|(file, _)| file == name);
        String::from_utf8(found.unwrap().1.clone()).unwrap()
    };
    assert!(told("notebook/About page-key.md").contains("Mara keeps the key."));
    let whole: Value = serde_json::from_str(&told("wordperch.json")).unwrap();
    assert!(whole.to_string().contains("\"href\":\"two\""));

    let history: NotePageHistory = get(&world, ANN, &format!("{path}/changes")).await;
    let undo = format!("me/notebook/changes/{}/undo", history.changes[0].id);
    assert_eq!(send(&world, ANN, Method::POST, &undo, None).await.0, 200);
    let read: NotePage = get(&world, ANN, &path).await;
    assert_eq!(read.blocks[1].text, "Jory keeps the key.");
    assert_eq!(read.blocks[1].fields.as_ref().unwrap()["source"], "quoted");

    assert_eq!(send(&world, ANN, Method::DELETE, &path, None).await.0 / 100, 2);
    assert_eq!(send(&world, ANN, Method::GET, &path, None).await.0, 404);
}

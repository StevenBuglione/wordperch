use axum::http::Method;
use rusqlite::params;
use serde_json::{Value, json};

use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, OTHER_BOOK, World};
use super::desk::{PAGES, page, post, send, words};
use super::tv::{on_tv, pair as television};

const WHY: &str = "Both keep a light for someone who may not come back.";
const PAIR: &str = "me/notebook/pairs/pair-one";

fn source(book: &str) -> String {
    json!({"kind": "passage", "book": book, "edition": "e1", "href": "one", "start": 1, "end": 9, "chapter": 1})
        .to_string()
}

async fn paired() -> World {
    let world = World::new();
    television(&world, ANN);
    world.read(ANN, "e1", "one", 2_000);
    world.read(ANN, "e2", "one", 2_000);
    for (id, book) in [("page-lamp", BOOK), ("page-ferry", OTHER_BOOK)] {
        post(&world, ANN, PAGES, &page(id, Some(book), &[words("b1", "A light.")])).await;
    }
    let places = json!([{"book": BOOK, "edition": "e1", "section": 0, "offset": 9},
        {"book": OTHER_BOOK, "edition": "e2", "section": 0, "offset": 9}])
    .to_string();
    let row = params![
        "pair-one",
        ANN,
        "page-lamp",
        "b1",
        BOOK,
        source(BOOK),
        "The lamp burned.",
        "page-ferry",
        "b1",
        OTHER_BOOK,
        source(OTHER_BOOK),
        "The ferry rang.",
        WHY,
        places,
    ];
    world
        .db
        .execute(
            "INSERT INTO notebook_pair VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,5,NULL)",
            row,
        )
        .unwrap();
    world
}

async fn seen(world: &World, id: &str) -> Value {
    let (status, page) = send(world, ANN, Method::GET, &format!("{PAGES}/{id}"), None).await;
    assert_eq!(status, 200, "{page}");
    page
}

#[tokio::test]
async fn a_page_shows_both_passages_and_the_sentence_until_the_reader_removes_them() {
    let world = paired().await;
    let lamp = seen(&world, "page-lamp").await;
    let pair = &lamp["pairs"][0];
    assert_eq!(pair["why"], WHY);
    assert_eq!(
        (&pair["here"]["quote"], &pair["there"]["quote"]),
        (&json!("The lamp burned."), &json!("The ferry rang."))
    );
    assert_eq!(
        (&pair["there"]["page"], &pair["there"]["block"]),
        (&json!("page-ferry"), &json!("b1"))
    );
    assert!(
        pair["there"]["bookTitle"]
            .as_str()
            .is_some_and(|title| !title.is_empty())
    );
    let ferry = seen(&world, "page-ferry").await;
    assert_eq!(ferry["pairs"][0]["here"]["quote"], "The ferry rang.");

    assert_eq!(send(&world, BOB, Method::DELETE, PAIR, None).await.0, 404);
    assert_eq!(send(&world, ANN, Method::DELETE, PAIR, None).await.0, 204);
    for id in ["page-lamp", "page-ferry"] {
        assert_eq!(seen(&world, id).await.get("pairs"), None, "{id}");
    }
    let again = send(&world, ANN, Method::DELETE, PAIR, None).await.0;
    assert_eq!(again, 204, "a second tap is no error");
    let unknown = send(&world, ANN, Method::DELETE, "me/notebook/pairs/pair-two", None)
        .await
        .0;
    assert_eq!(unknown, 404);
}

#[tokio::test]
async fn a_pair_waits_while_one_of_its_books_is_private() {
    let world = paired().await;
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)";
    world.db.execute(private, [ANN, OTHER_BOOK]).unwrap();
    assert_eq!(seen(&world, "page-lamp").await.get("pairs"), None);
    world.db.execute("DELETE FROM ai_book_policy", []).unwrap();
    assert_eq!(seen(&world, "page-lamp").await["pairs"][0]["why"], WHY);
}

#[tokio::test]
async fn a_tv_shows_a_pair_only_while_both_books_may_be_opened() {
    let world = paired().await;
    let (_, page) = on_tv(&world, ANN, Method::GET, "/pages/page-lamp").await;
    assert_eq!(page["pairs"][0]["why"], WHY, "{page}");
    world
        .db
        .execute_batch(
            "INSERT INTO library_series(id) VALUES('work-ledger');
             INSERT INTO library_copy VALUES('work-ledger','work-ledger','c1','12','121','origin',0,NULL);
             UPDATE notebook_pair SET other_book_id='work-ledger';",
        )
        .unwrap();
    let (status, page) = on_tv(&world, ANN, Method::GET, "/pages/page-lamp").await;
    assert_eq!((status, page.get("pairs")), (200, None), "{page}");
}

use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, ORIGIN, World, cookie_of};
use super::super::{route, serve};
use super::desk::{PAGES, page, post, rewrite, send, words};

const TV: &str = "display/me/notebook";
const LEDGER: &str = "work-ledger";

fn tv_of(reader: &str) -> String {
    if reader == ANN { "T" } else { "U" }.repeat(43)
}

pub(super) fn pair(world: &World, reader: &str) {
    world
        .db
        .execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,5)",
            params![
                wordperch_store::uuid().unwrap(),
                reader,
                "Living room",
                verifier(&tv_of(reader)).as_slice(),
                now() + 100
            ],
        )
        .unwrap();
}

async fn called(world: &World, cookie: String, method: Method, path: &str) -> (u16, Value) {
    let request = Request::builder()
        .method(method.clone())
        .uri(format!("/api/v2/{path}"))
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, ORIGIN)
        .body(Body::empty())
        .unwrap();
    let route = route(&method, path).unwrap_or_else(|| panic!("no route for {path}"));
    let reply = Box::pin(serve(&world.api, request, route)).await.unwrap();
    let status = reply.status().as_u16();
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

pub(super) async fn on_tv(world: &World, reader: &str, method: Method, path: &str) -> (u16, Value) {
    let cookie = format!("wordperch-display={}", tv_of(reader));
    called(world, cookie, method, &format!("{TV}{path}")).await
}

async fn written() -> (World, String) {
    let world = World::new();
    pair(&world, ANN);
    pair(&world, BOB);
    let made = page("page-tide", Some(BOOK), &[words("b1", "The tide keeps the lamp.")]);
    post(&world, ANN, PAGES, &made).await;
    let edit = rewrite("edit-one", "b1", "A kept lamp.");
    let changed = post(&world, ANN, &format!("{PAGES}/page-tide/changes"), &edit).await;
    (world, changed.change.id)
}

#[tokio::test]
async fn a_tv_reads_pages_and_undoes_a_change() {
    let (world, change) = written().await;
    let (status, home) = on_tv(&world, ANN, Method::GET, "").await;
    assert_eq!((status, &home["books"][0]["book"]), (200, &json!(BOOK)), "{home}");
    let (status, journal) = on_tv(&world, ANN, Method::GET, &format!("/books/{BOOK}")).await;
    assert_eq!((status, &journal["pages"][0]["id"]), (200, &json!("page-tide")));
    let (_, read) = on_tv(&world, ANN, Method::GET, "/pages/page-tide").await;
    assert_eq!(read["blocks"][0]["text"], "A kept lamp.");
    let (_, history) = on_tv(&world, ANN, Method::GET, "/pages/page-tide/changes").await;
    assert_eq!(history["changes"].as_array().unwrap().len(), 2);
    let undo = format!("/pages/page-tide/changes/{change}/undo");
    let (status, undone) = on_tv(&world, ANN, Method::POST, &undo).await;
    assert_eq!(status, 200, "{undone}");
    let (_, read) = on_tv(&world, ANN, Method::GET, "/pages/page-tide").await;
    assert_eq!(read["blocks"][0]["text"], "The tide keeps the lamp.");
}

#[tokio::test]
async fn a_tv_never_deletes_a_page_by_undoing_how_it_was_made() {
    let (world, _) = written().await;
    let (_, history) = on_tv(&world, ANN, Method::GET, "/pages/page-tide/changes").await;
    let made = history["changes"].as_array().unwrap().last().unwrap();
    assert_eq!(made["pagesAdded"], 1, "{made}");
    let undo = format!("/pages/page-tide/changes/{}/undo", made["id"].as_str().unwrap());
    assert_eq!(on_tv(&world, ANN, Method::POST, &undo).await.0, 404);
    assert_eq!(on_tv(&world, ANN, Method::GET, "/pages/page-tide").await.0, 200);
}

#[tokio::test]
async fn a_tv_sees_only_its_own_readers_notes() {
    let (world, change) = written().await;
    let (_, home) = on_tv(&world, BOB, Method::GET, "").await;
    assert_eq!((&home["books"], &home["recent"]), (&json!([]), &json!([])));
    let (_, journal) = on_tv(&world, BOB, Method::GET, &format!("/books/{BOOK}")).await;
    assert_eq!(journal["pages"], json!([]));
    for path in ["/pages/page-tide", "/pages/page-tide/changes"] {
        assert_eq!(on_tv(&world, BOB, Method::GET, path).await.0, 404, "{path}");
    }
    let undo = format!("/pages/page-tide/changes/{change}/undo");
    assert_eq!(on_tv(&world, BOB, Method::POST, &undo).await.0, 404);
    let own = page("page-bob", Some(BOOK), &[words("b1", "Mine.")]);
    post(&world, BOB, PAGES, &own).await;
    let through_own = format!("/pages/page-bob/changes/{change}/undo");
    assert_eq!(on_tv(&world, BOB, Method::POST, &through_own).await.0, 404);
    let phone = format!("wordperch-reader={}", cookie_of(ANN));
    assert_eq!(called(&world, phone, Method::GET, TV).await.0, 401, "a phone's sign-in");
    let (_, read) = send(&world, ANN, Method::GET, &format!("{PAGES}/page-tide"), None).await;
    assert_eq!(read["blocks"][0]["text"], "A kept lamp.");
}

#[tokio::test]
async fn a_tv_hides_notes_about_a_book_its_reader_can_no_longer_open() {
    let (world, change) = written().await;
    world
        .db
        .execute_batch(&format!(
            "INSERT INTO library_series(id) VALUES('{LEDGER}');
             INSERT INTO library_copy VALUES('{LEDGER}','{LEDGER}','c1','12','121','origin',0,NULL);
             UPDATE notebook_page SET book_id='{LEDGER}' WHERE id='page-tide';"
        ))
        .unwrap();
    let (status, home) = on_tv(&world, ANN, Method::GET, "").await;
    assert_eq!(status, 200, "{home}");
    assert_eq!((&home["books"], &home["recent"]), (&json!([]), &json!([])));
    assert_eq!(
        on_tv(&world, ANN, Method::GET, &format!("/books/{LEDGER}")).await.0,
        404
    );
    for path in ["/pages/page-tide", "/pages/page-tide/changes"] {
        assert_eq!(on_tv(&world, ANN, Method::GET, path).await.0, 404, "{path}");
    }
    let undo = format!("/pages/page-tide/changes/{change}/undo");
    assert_eq!(on_tv(&world, ANN, Method::POST, &undo).await.0, 404);
}

#[test]
fn nothing_is_written_from_a_tv() {
    for (method, path) in [
        (Method::POST, "/pages"),
        (Method::DELETE, "/pages/page-tide"),
        (Method::POST, "/pages/page-tide/changes"),
        (Method::POST, "/books/work-lantern/one-page"),
        (Method::POST, "/way/rules"),
    ] {
        assert!(route(&method, &format!("{TV}{path}")).is_none(), "{method} {path}");
    }
}

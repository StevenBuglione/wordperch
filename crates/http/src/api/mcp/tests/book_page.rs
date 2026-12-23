use std::time::{Duration, Instant};

use axum::body::{Body, to_bytes};
use wordperch_crypto::tokens::verifier;

use super::*;

const SESSION: &str = "kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk";

fn sign_in(world: &World) {
    let later = now() + 3600;
    world
        .db
        .execute(
            "INSERT INTO reader_session VALUES(?,'r1',?)",
            rusqlite::params![verifier(SESSION).as_slice(), later],
        )
        .unwrap();
}

async fn open(world: &World) -> Value {
    let asked = axum::http::Request::builder()
        .uri(format!("/api/v2/books/{LANTERN}/detail"))
        .header("cookie", format!("wordperch-reader={SESSION}"))
        .body(Body::empty())
        .unwrap();
    let reply = Box::pin(world.api.serve(asked)).await.unwrap();
    let status = reply.status().as_u16();
    let body = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
    let page: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, 200, "{page}");
    page
}

#[tokio::test]
async fn the_page_opens_as_before_once_the_reader_has_their_own_account() {
    let world = World::new();
    sign_in(&world);
    let before = open(&world).await;
    world
        .db
        .execute_batch(
            "INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
             VALUES('r1','ada','x',randomblob(32),1,1);
             INSERT INTO account_session SELECT verifier FROM reader_session;",
        )
        .unwrap();
    assert_eq!(before, open(&world).await);
}

#[tokio::test]
async fn the_page_opens_while_a_large_book_is_still_on_its_way() {
    let world = World::new();
    sign_in(&world);
    world
        .db
        .execute_batch("DELETE FROM reading_block; DELETE FROM reading_resource; DELETE FROM reading_edition;")
        .unwrap();
    world.kavita.delay_downloads(Duration::from_secs(20));
    let asked = Instant::now();
    let page = open(&world).await;
    assert!(asked.elapsed() < Duration::from_secs(12), "{:?}", asked.elapsed());
    assert_eq!(page["book"]["id"], LANTERN);
    let again = Instant::now();
    open(&world).await;
    assert!(again.elapsed() < Duration::from_secs(3), "{:?}", again.elapsed());
}

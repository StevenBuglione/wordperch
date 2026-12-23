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

fn open_administration(world: &World) -> String {
    const ADMIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    world.db.execute("UPDATE installation SET owner='Ada'", []).unwrap();
    world
        .db
        .execute(
            "INSERT INTO admin_session(verifier,expiry) VALUES(?,?)",
            rusqlite::params![verifier(ADMIN).as_slice(), now() + 3600],
        )
        .unwrap();
    format!("wordperch-owner={ADMIN}")
}

async fn add_ons(world: &World, slot: &str, cookies: &str) -> (u16, Value) {
    let asked = axum::http::Request::builder()
        .uri(format!("/api/v2/plugin-views?slot={slot}&book={LANTERN}"))
        .header("cookie", cookies)
        .body(Body::empty())
        .unwrap();
    let reply = Box::pin(world.api.serve(asked)).await.unwrap();
    let status = reply.status().as_u16();
    let body = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn a_book_keeps_its_add_ons_while_the_reader_has_administration_open() {
    let world = World::new();
    sign_in(&world);
    let admin = open_administration(&world);
    let reader = format!("wordperch-reader={SESSION}");
    let both = format!("{reader}; {admin}");
    for slot in ["book_detail", "reader"] {
        assert_eq!(
            add_ons(&world, slot, &reader).await,
            (200, json!({"views": []})),
            "{slot}"
        );
        assert_eq!(
            add_ons(&world, slot, &both).await,
            (200, json!({"views": []})),
            "{slot}"
        );
        let (status, _) = add_ons(&world, slot, &admin).await;
        assert_eq!(status, 401, "{slot} needs a reader");
    }
}

async fn status(world: &World, uri: &str, cookies: &str) -> u16 {
    let asked = axum::http::Request::builder()
        .uri(uri)
        .header("cookie", cookies)
        .body(Body::empty())
        .unwrap();
    match tokio::time::timeout(Duration::from_secs(20), Box::pin(world.api.serve(asked))).await {
        Ok(Ok(reply)) => reply.status().as_u16(),
        Ok(Err(_)) => 0,
        Err(_) => 1,
    }
}

fn filled(path: &str) -> String {
    path.split('/')
        .map(|part| match part {
            "{edition}" => "e1",
            "{id}" | "{book}" => LANTERN,
            other if other.starts_with('{') => "x",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[tokio::test]
async fn open_administration_takes_nothing_away_from_a_reader() {
    let world = World::new();
    sign_in(&world);
    let admin = open_administration(&world);
    let reader = format!("wordperch-reader={SESSION}");
    let both = format!("{reader}; {admin}");
    let mut asked = 0;
    let mut lost = Vec::new();
    for item in wordperch_contract::operations::paths() {
        if !item
            .operations
            .iter()
            .any(|o| matches!(o.method, wordperch_contract::contract::Method::Get))
        {
            continue;
        }
        let uri = filled(item.path);
        let alone = status(&world, &uri, &reader).await;
        let with_admin = status(&world, &uri, &both).await;
        asked += 1;
        if !matches!(alone, 401 | 403) && matches!(with_admin, 401 | 403) {
            lost.push(format!("{} {alone} -> {with_admin}", item.path));
        }
    }
    assert!(asked > 100, "only {asked} requests were compared");
    assert!(lost.is_empty(), "{lost:#?}");
}

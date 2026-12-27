use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::super::index;
use super::world::{ANN, BOB, BOOK, FILES, TRAILER, TV, World};

const TRAILERS: &str = "display/me/video/trailers";

fn part() -> Value {
    json!({"part": "trailer"})
}

async fn linked() -> (World, String) {
    let world = World::with_films().await;
    let found = world.get(ANN, "admin/screen/films?words=tide").await;
    let film = &found["films"][0];
    assert_eq!(
        (&film["title"], &film["year"], &film["trailers"]),
        (&json!("Tide"), &json!(2020), &json!(1))
    );
    let link = json!({"book": BOOK, "about": "book", "film": {"relation": "adaptation", "film": film["id"]}});
    world.ok(ANN, "POST", "admin/screen/links", &link).await;
    let work = film["id"].as_str().unwrap().to_owned();
    (world, work)
}

async fn started(world: &World, who: &str, work: &str) -> String {
    let own = if who == TV { "display/me" } else { "me" };
    let play = world
        .ok(who, "POST", &format!("{own}/video/works/{work}/play"), &part())
        .await;
    assert_eq!(play["mediaType"], "video/mp4");
    let address = play["address"].as_str().unwrap();
    address.strip_prefix("api/v2/").unwrap().to_owned()
}

async fn sent(world: &World, address: &str, range: &[(&str, &str)]) -> (StatusCode, Option<String>, Vec<u8>) {
    let reply = world.reply("", "GET", address, &Value::Null, range).await;
    let status = reply.status();
    let shown = reply
        .headers()
        .get("content-range")
        .map(|value| value.to_str().unwrap().to_owned());
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    (status, shown, bytes.to_vec())
}

#[tokio::test]
async fn a_linked_book_has_a_trailer_on_the_tv_and_the_server_sends_it_in_ranges() {
    let (world, work) = linked().await;
    let listed = world.get(TV, TRAILERS).await;
    assert_eq!(listed, json!({"books": [{"book": BOOK, "work": work}]}));
    let shown = world.get(TV, &format!("display/me/books/{BOOK}/screen")).await;
    assert_eq!(shown["films"][0]["trailer"], true);

    let address = started(&world, TV, &work).await;
    assert_eq!(
        sent(&world, &address, &[]).await,
        (StatusCode::OK, None, TRAILER.to_vec())
    );
    let (status, range, bytes) = sent(&world, &address, &[("range", "bytes=2-6")]).await;
    assert_eq!(
        (status, bytes.as_slice()),
        (StatusCode::PARTIAL_CONTENT, &TRAILER[2..=6])
    );
    assert_eq!(range, Some(format!("bytes 2-6/{}", TRAILER.len())));
    let past = sent(&world, &address, &[("range", "bytes=900-")]).await;
    assert_eq!(past.0, StatusCode::RANGE_NOT_SATISFIABLE);

    let made_up = format!("play/main?ticket={}", "x".repeat(43));
    assert_eq!(sent(&world, &made_up, &[]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(sent(&world, "play/main", &[]).await.0, StatusCode::UNAUTHORIZED);
    let other = address.replace("main", "segment-1");
    assert_eq!(sent(&world, &other, &[]).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn only_those_an_admin_chose_may_watch_and_losing_it_ends_what_plays() {
    let (world, work) = linked().await;
    let play = format!("me/video/works/{work}/play");
    let shown = world.get(BOB, &format!("me/books/{BOOK}/screen")).await;
    assert_eq!(shown["films"][0]["trailer"], false);
    assert_eq!(
        world.refused(BOB, "POST", &play, &part()).await,
        (404, "video_not_found".to_owned())
    );

    let readers = format!("admin/video/sources/{FILES}/readers");
    let sources = world.ok(ANN, "PUT", &readers, &json!({"readers": [ANN, BOB]})).await;
    assert_eq!(sources["sources"][0]["readers"], json!([ANN, BOB]));
    let address = started(&world, BOB, &work).await;
    assert_eq!(sent(&world, &address, &[]).await.0, StatusCode::OK);

    world.ok(ANN, "PUT", &readers, &json!({"readers": [ANN]})).await;
    assert_eq!(sent(&world, &address, &[]).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_ticket_ends_with_the_sign_in_it_was_made_for() {
    let (world, work) = linked().await;
    let address = started(&world, TV, &work).await;
    world.db.execute("UPDATE display_device SET expires_at=1", []).unwrap();
    assert_eq!(sent(&world, &address, &[]).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_shared_screen_shows_no_trailer_of_a_film_for_adults() {
    let (world, work) = linked().await;
    world
        .db
        .execute("UPDATE video_items SET minimum_age=18 WHERE kind='FILM'", [])
        .unwrap();
    assert_eq!(world.get(TV, TRAILERS).await, json!({"books": []}));
    let play = format!("display/me/video/works/{work}/play");
    assert_eq!(world.refused(TV, "POST", &play, &part()).await.0, 404);
    started(&world, ANN, &work).await;
}

#[tokio::test]
async fn a_link_outlives_its_plugin_and_finds_the_trailer_when_it_returns() {
    let (world, work) = linked().await;
    let host = world.api.plugin_host().await.unwrap();
    let address = started(&world, TV, &work).await;
    host.set_enabled(FILES, false).await.unwrap();
    assert_eq!(world.get(TV, TRAILERS).await, json!({"books": []}));
    assert_eq!(sent(&world, &address, &[]).await.0, StatusCode::CONFLICT);

    host.uninstall(FILES, false).await.unwrap();
    index::everything(&world.api).await.ok().unwrap();
    let links = world.get(ANN, &format!("admin/screen/links?book={BOOK}")).await;
    let film = &links["links"][0]["film"];
    assert_eq!((&film["title"], &film["copies"]), (&json!("Tide"), &json!(0)));

    std::fs::create_dir_all(world.films().join("Moved")).unwrap();
    for name in ["Tide (2020).mp4", "Tide (2020)-trailer.mp4"] {
        std::fs::rename(world.films().join(name), world.films().join("Moved").join(name)).unwrap();
    }
    world.install().await;
    world.choose().await;
    let found = async {
        while world.get(TV, TRAILERS).await == json!({"books": []}) {
            index::everything(&world.api).await.ok().unwrap();
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), found).await.unwrap();
    let address = started(&world, TV, &work).await;
    assert_eq!(sent(&world, &address, &[]).await.2, TRAILER);
}

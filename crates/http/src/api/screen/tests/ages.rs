use serde_json::{Value, json};
use wordperch_library_provider_api::AgeLimit;
use wordperch_testkit::library::data::RESTRICTED;
use wordperch_video_api::Ages;

use super::super::ages;
use super::world::{ANN, BOOK, FILES, KIT, TRAILER, TV, World};

const FILM: &[u8] = include_bytes!("../../../../../../tests/fixtures/films/tide.mp4");
const PICTURE: &[u8] = include_bytes!("../../../../../../tests/fixtures/covers/stays-pale-picture.jpg");

const fn limit(rating: i32, include_unrated: bool) -> AgeLimit {
    AgeLimit {
        rating,
        include_unrated,
    }
}

#[test]
fn a_shared_screen_and_a_readers_limit_both_count() {
    let below = |below, unknown| Some(Ages { below, unknown });
    assert_eq!(ages(None, false), None);
    assert_eq!(ages(None, true), below(18, true));
    assert_eq!(ages(Some(limit(8, false)), false), below(14, false));
    assert_eq!(
        ages(Some(limit(8, true)), true),
        below(14, false),
        "books without an age say nothing about films"
    );
    assert_eq!(ages(Some(limit(14, true)), true), below(18, false));
    assert_eq!(ages(Some(limit(0, false)), true), below(1, false));
}

async fn shared_with_kit() -> (World, String) {
    let world = World::having(&[
        ("Tide (2020).mp4", FILM),
        ("Tide (2020).jpg", PICTURE),
        ("Tide (2020)-trailer.mp4", TRAILER),
    ])
    .await;
    let work = world.get(ANN, "me/video").await["works"][0]["work"]
        .as_str()
        .unwrap()
        .to_owned();
    let link = json!({"book": BOOK, "about": "book", "film": {"relation": "adaptation", "film": work}});
    world.ok(ANN, "POST", "admin/screen/links", &link).await;
    let readers = format!("admin/video/sources/{FILES}/readers");
    world.ok(ANN, "PUT", &readers, &json!({"readers": [ANN, KIT]})).await;
    for listed in [
        "UPDATE catalog_sync SET age_rating=?, include_unrated=1 WHERE principal_id=?",
        "INSERT INTO catalog_progress(principal_id,connection_id,upstream_series,upstream_chapter,pages_read)
         SELECT ?2, 'c1', 10, 0, 0 WHERE ?1 IS NOT NULL",
    ] {
        let values = rusqlite::params![RESTRICTED.age_limit, KIT];
        world.db.execute(listed, values).unwrap();
    }
    (world, work)
}

fn rated(world: &World, age: Option<u8>) {
    world.db.execute("UPDATE video_items SET minimum_age=?", [age]).unwrap();
}

async fn sees(world: &World, who: &str, work: &str) -> Vec<&'static str> {
    let on = if who == TV { "display/me" } else { "me" };
    let film = format!("{on}/video/works/{work}");
    let mut seen = Vec::new();
    let shelf = world.get(who, &format!("{on}/video")).await;
    if shelf != json!({"films": false, "series": false, "works": []}) {
        seen.push("shelf");
    }
    if world.get(who, &format!("{on}/video/continue")).await != json!({"works": []}) {
        seen.push("continue");
    }
    let book = world.get(who, &format!("{on}/books/{BOOK}/screen")).await;
    if book != json!({"films": []}) {
        seen.push("book");
    }
    if who == TV && world.get(TV, "display/me/video/trailers").await != json!({"books": []}) {
        seen.push("trailers");
    }
    for (name, verb, path, body) in [
        ("page", "GET", film.clone(), Value::Null),
        ("picture", "GET", format!("{film}/artwork/backdrop"), Value::Null),
        ("play", "POST", format!("{film}/play"), json!({"part": "main"})),
        ("trailer", "POST", format!("{film}/play"), json!({"part": "trailer"})),
        ("watched", "PUT", format!("{film}/watched"), json!({"watched": false})),
    ] {
        match world.send(who, verb, &path, &body).await.0 {
            200..=299 => seen.push(name),
            status => assert_eq!(status, 404, "{verb} {path}"),
        }
    }
    seen
}

#[tokio::test]
async fn a_film_of_unknown_age_is_hidden_from_a_reader_with_an_age_limit() {
    let (world, work) = shared_with_kit().await;
    let all = ["shelf", "book", "page", "picture", "play", "trailer", "watched"];
    let on_tv = [
        "shelf", "book", "trailers", "page", "picture", "play", "trailer", "watched",
    ];
    let nothing: [&str; 0] = [];
    for (age, kit, ann_on_tv) in [
        (Some(12), true, true),
        (None, false, true),
        (Some(16), false, true),
        (Some(18), false, false),
    ] {
        rated(&world, age);
        assert_eq!(sees(&world, ANN, &work).await, all, "{age:?}: no limit");
        let expected: &[&str] = if kit { &all } else { &nothing };
        assert_eq!(sees(&world, KIT, &work).await, expected, "{age:?}: a limit");
        let expected: &[&str] = if ann_on_tv { &on_tv } else { &nothing };
        assert_eq!(sees(&world, TV, &work).await, expected, "{age:?}: a shared screen");
    }
    world
        .db
        .execute("UPDATE display_device SET principal_id=?", [KIT])
        .unwrap();
    for (age, expected) in [(Some(12), &on_tv[..]), (None, &nothing[..])] {
        rated(&world, age);
        assert_eq!(
            sees(&world, TV, &work).await,
            expected,
            "{age:?}: a limit on a shared screen"
        );
    }
}

#[tokio::test]
async fn a_film_kept_off_the_tv_is_nowhere_on_it_and_stays_with_its_reader() {
    let (world, work) = shared_with_kit().await;
    rated(&world, Some(12));
    let before = sees(&world, ANN, &work).await;
    let nothing: [&str; 0] = [];
    let off = format!("me/video/works/{work}/off-tv");
    assert_eq!(world.send(ANN, "PUT", &off, &json!({"offTv": true})).await.0, 204);
    assert_eq!(sees(&world, TV, &work).await, nothing);
    assert_eq!(sees(&world, ANN, &work).await, before);
    assert_eq!(world.send(ANN, "PUT", &off, &json!({"offTv": false})).await.0, 204);
    assert!(sees(&world, TV, &work).await.contains(&"trailers"));
}

#[tokio::test]
async fn history_reaches_past_films_a_reader_may_no_longer_watch() {
    let (world, work) = shared_with_kit().await;
    rated(&world, Some(12));
    world
        .db
        .execute(
            "INSERT INTO screen_works(id, kind, title, name, added_at) VALUES ('gone', 'FILM', 'Gone', 'gone', 1)",
            [],
        )
        .unwrap();
    for at in 100..160 {
        remembered(&world, "gone", at);
    }
    remembered(&world, &work, 10);
    let seen = world.get(KIT, "me/video/history").await;
    assert_eq!(seen["watched"].as_array().unwrap().len(), 1);
    assert_eq!(seen["watched"][0]["startedAt"], 10);
}

fn remembered(world: &World, work: &str, at: i64) {
    let values = rusqlite::params![format!("play-{at}"), KIT, work, at];
    let kept = "INSERT INTO watch_history(id, principal_id, work, started_at, ended_at) VALUES (?1, ?2, ?3, ?4, ?4)";
    world.db.execute(kept, values).unwrap();
}

#[tokio::test]
async fn a_film_that_loses_its_age_stops_and_leaves_no_trace_for_a_reader_with_a_limit() {
    let (world, work) = shared_with_kit().await;
    rated(&world, Some(12));
    let path = format!("me/video/works/{work}/play");
    let playing = world.ok(KIT, "POST", &path, &json!({"part": "main"})).await;
    let report = format!("me/video/plays/{}/report", playing["play"].as_str().unwrap());
    let place = json!({"positionMs": 3_000_000, "durationMs": 6_000_000});
    let told = world.send(KIT, "POST", &report, &place).await;
    assert!(told.0 < 300, "{told:?}");
    let address = playing["address"].as_str().unwrap().strip_prefix("api/v2/").unwrap();
    assert_eq!(world.send("", "GET", address, &Value::Null).await.0, 200);
    let going = world.get(KIT, "me/video/continue").await;
    assert_eq!(going["works"][0]["title"], "Tide");

    rated(&world, None);
    assert_eq!(world.send("", "GET", address, &Value::Null).await.0, 404);
    assert_eq!(world.get(KIT, "me/video/continue").await, json!({"works": []}));
    assert_eq!(world.get(KIT, "me/video/history").await, json!({"watched": []}));

    rated(&world, Some(12));
    let going = world.get(KIT, "me/video/continue").await;
    assert_eq!(
        going["works"][0]["place"]["positionMs"], 3_000_000,
        "the place itself is kept"
    );
}

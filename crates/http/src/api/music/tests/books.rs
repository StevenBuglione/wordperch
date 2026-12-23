use serde_json::{Value, json};
use wordperch_music_api::contract::Provider as _;
use wordperch_testkit::music::QUIET;

use super::world::{ANN, BOB, BOOK, World};

const PLACES: &str = "me/music/hello-remote/destinations";
const PLAYER: &str = "me/music/hello-remote/player";

fn music() -> String {
    format!("me/books/{BOOK}/music")
}

fn pick(source: &str, item: &str) -> Value {
    json!({"set": "music", "source": source, "item": item, "edition": "e1"})
}

fn with(mut change: Value, name: &str, value: Value) -> Value {
    change.as_object_mut().unwrap().insert(name.to_owned(), value);
    change
}

async fn moved(world: &World, from: &str, to: &str) -> Value {
    let step = json!({"edition": "e1", "from": from, "to": to});
    world.ok(ANN, "POST", &format!("{}/chapter", music()), &step).await
}

#[tokio::test]
async fn music_is_chosen_for_a_book_and_its_chapters() {
    let world = World::with("hello-remote", &[ANN]).await;
    let path = music();
    let shown = format!("{path}?edition=e1");
    assert_eq!(world.get(ANN, &shown).await, json!({"on": false, "chapters": []}));
    let evening =
        json!({"kind": "playlist", "source": "hello-remote", "item": "evening", "title": "Evening", "available": true});
    let chosen = world.ok(ANN, "PUT", &path, &pick("hello-remote", "evening")).await;
    assert_eq!(chosen, json!({"on": false, "book": evening, "chapters": []}));
    let run = json!({"set": "none", "edition": "e1", "chapters": ["two", "three"], "on": true});
    let chosen = world.ok(ANN, "PUT", &path, &run).await;
    let silence = json!({"kind": "none", "available": true});
    let expected = json!({"on": true, "book": evening, "chapters": [
        {"href": "two", "music": silence}, {"href": "three", "music": silence},
    ]});
    assert_eq!(chosen, expected);
    let back = json!({"set": "nothing", "edition": "e1", "chapters": ["two"]});
    let chosen = world.ok(ANN, "PUT", &path, &back).await;
    assert_eq!(chosen["chapters"], json!([{"href": "three", "music": silence}]));
    assert_eq!(world.get(BOB, &shown).await, json!({"on": false, "chapters": []}));

    let wrong = (422, "invalid_music_choice".to_owned());
    for odd in [
        json!({"set": "music", "source": "hello-remote"}),
        json!({"set": "none", "item": "evening"}),
        json!({"set": "none", "chapters": ["two"]}),
        json!({"set": "none", "edition": "e1", "chapters": []}),
        json!({"set": "none", "edition": "e1", "chapters": ["nowhere"]}),
        json!({"edition": "e1", "chapters": ["two"]}),
    ] {
        assert_eq!(world.refused(ANN, "PUT", &path, &odd).await, wrong, "{odd}");
    }
    let missing = world.refused(ANN, "PUT", &path, &pick("hello-remote", "nothing")).await;
    assert_eq!(missing, (404, "music_not_found".to_owned()));
    let theirs = world.refused(BOB, "PUT", &path, &pick("hello-remote", "evening")).await;
    assert_eq!(theirs, (404, "music_source_not_found".to_owned()));

    world
        .ok(
            "owner",
            "PUT",
            "admin/music/sources/hello-remote/readers",
            &json!({"readers": []}),
        )
        .await;
    let kept = world.get(ANN, &shown).await;
    assert_eq!(
        (&kept["book"]["title"], &kept["book"]["available"]),
        (&json!("Evening"), &json!(false))
    );
}

#[tokio::test]
async fn a_chapter_changes_the_music_only_when_the_reader_switched_it_on() {
    let world = World::with("hello-remote", &[ANN]).await;
    let path = music();
    let change = async |body: Value| world.ok(ANN, "PUT", &path, &body).await;
    change(pick("hello-remote", "evening")).await;
    change(with(pick("hello-remote", QUIET), "chapters", json!(["two"]))).await;
    change(json!({"set": "none", "edition": "e1", "chapters": ["three"]})).await;
    world.ok(ANN, "PUT", PLACES, &json!({"destination": "study"})).await;
    let playing = async || {
        let now = world.get(ANN, PLAYER).await;
        (now["playing"] == true).then(|| now["item"]["id"].as_str().unwrap().to_owned())
    };

    assert_eq!(
        moved(&world, "one", "two").await,
        json!({"changed": false, "started": false})
    );
    assert_eq!(playing().await, None, "music that is switched off started");

    change(json!({"on": true})).await;
    let paused = moved(&world, "one", "two").await;
    assert_eq!((&paused["changed"], &paused["started"]), (&json!(true), &json!(false)));
    assert_eq!(playing().await, None, "a chapter started music the reader had not");

    world
        .ok(ANN, "POST", PLAYER, &json!({"action": "play", "item": "evening"}))
        .await;
    world
        .ok(ANN, "POST", PLAYER, &json!({"action": "seek", "seconds": 30}))
        .await;
    assert_eq!(moved(&world, "one", "one").await["changed"], json!(false));
    assert_eq!(
        world.get(ANN, PLAYER).await["positionSeconds"],
        json!(30),
        "the same music started again"
    );
    assert_eq!(moved(&world, "one", "two").await["started"], json!(true));
    assert_eq!(playing().await.as_deref(), Some(QUIET));
    let silent = moved(&world, "two", "three").await;
    assert_eq!(
        (&silent["music"]["kind"], &silent["started"]),
        (&json!("none"), &json!(false))
    );
    assert_eq!(playing().await, None);
    assert_eq!(moved(&world, "three", "one").await["started"], json!(true));
    assert_eq!(playing().await.as_deref(), Some("evening"));

    world.service.loses("study");
    let step = json!({"edition": "e1", "from": "three", "to": "one"});
    let gone = (409, "music_destination_gone".to_owned());
    let chapter = format!("{path}/chapter");
    assert_eq!(world.refused(ANN, "POST", &chapter, &step).await, gone);
    world.service.brings_back_playing("study");
    assert_eq!(
        world.refused(ANN, "POST", &chapter, &step).await,
        gone,
        "a lost place started by itself"
    );
    assert!(!world.service.plays_at("kitchen"));
}

#[tokio::test]
async fn music_this_device_plays_is_only_named() {
    let world = World::with("hello-music", &[ANN]).await;
    let path = music();
    let (album, track) = (
        world.first("hello-music", "albums").await,
        world.first("hello-music", "tracks").await,
    );
    world
        .ok(ANN, "PUT", &path, &with(pick("hello-music", &album), "on", json!(true)))
        .await;
    world
        .ok(
            ANN,
            "PUT",
            &path,
            &with(pick("hello-music", &track), "chapters", json!(["two"])),
        )
        .await;
    let step = moved(&world, "one", "two").await;
    assert_eq!(
        (&step["music"]["item"], &step["music"]["kind"]),
        (&json!(track), &json!("track"))
    );
    assert_eq!((&step["changed"], &step["started"]), (&json!(true), &json!(false)));
}

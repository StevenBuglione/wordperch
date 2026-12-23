use serde_json::{Value, json};
use wordperch_music_api::contract::{Provider as _, Trouble};
use wordperch_testkit::music::QUIET;

use super::world::{ANN, BOB, World};

const PLAYER: &str = "me/music/hello-remote/player";
const PLACES: &str = "me/music/hello-remote/destinations";
const READERS: &str = "admin/music/sources/hello-remote/readers";

fn play(item: &str) -> Value {
    json!({"action": "play", "item": item})
}

fn place(id: &str) -> Value {
    json!({"destination": id})
}

async fn world() -> World {
    World::with("hello-remote", &[ANN, BOB]).await
}

#[tokio::test]
async fn nothing_plays_until_the_reader_chooses_a_place_and_asks() {
    let world = world().await;
    let sources = world.get(ANN, "me/music").await;
    let can = &sources["sources"][0]["can"];
    assert_eq!(
        (&can["streams"], &can["controls"], &can["destinations"]),
        (&json!(false), &json!(true), &json!(true))
    );
    assert_eq!(can["actions"].as_array().unwrap().len(), 8);
    let needed = (409, "music_destination_needed".to_owned());
    assert_eq!(world.refused(ANN, "POST", PLAYER, &play("evening")).await, needed);
    assert_eq!(world.get(ANN, PLAYER).await, json!({"playing": false}));
    let nowhere = world.refused(ANN, "PUT", PLACES, &place("attic")).await;
    assert_eq!(nowhere, (404, "music_destination_not_found".to_owned()));
    let places = world.ok(ANN, "PUT", PLACES, &place("study")).await;
    assert_eq!(
        places,
        json!({"destinations": [
            {"id": "study", "name": "Study", "chosen": true, "busy": false},
            {"id": "kitchen", "name": "Kitchen", "chosen": false, "busy": false},
        ]})
    );
    assert!(!world.service.plays_at("study"), "choosing a place started the music");
    let now = world.ok(ANN, "POST", PLAYER, &play("evening")).await;
    assert_eq!((&now["playing"], &now["item"]["id"]), (&json!(true), &json!("evening")));
    assert!(world.service.plays_at("study") && !world.service.plays_at("kitchen"));
    for (command, field, value) in [
        (json!({"action": "volume", "volume": 20}), "volume", json!(20)),
        (json!({"action": "seek", "seconds": 9}), "positionSeconds", json!(9)),
        (json!({"action": "repeat", "repeat": "one"}), "repeat", json!("one")),
        (json!({"action": "shuffle", "shuffle": true}), "shuffle", json!(true)),
        (json!({"action": "pause"}), "playing", json!(false)),
        (json!({"action": "play"}), "playing", json!(true)),
    ] {
        assert_eq!(world.ok(ANN, "POST", PLAYER, &command).await[field], value, "{command}");
    }
    for odd in [
        json!({"action": "volume", "volume": 101}),
        json!({"action": "seek"}),
        json!({"action": "play", "item": ""}),
    ] {
        let refusal = world.refused(ANN, "POST", PLAYER, &odd).await;
        assert_eq!(refusal, (422, "invalid_music_request".to_owned()), "{odd}");
    }
}

#[tokio::test]
async fn a_place_belongs_to_the_reader_who_chose_it() {
    let world = world().await;
    world.ok(ANN, "PUT", PLACES, &place("study")).await;
    world.ok(ANN, "POST", PLAYER, &play("evening")).await;
    let busy = (409, "music_destination_busy".to_owned());
    assert_eq!(world.refused(BOB, "PUT", PLACES, &place("study")).await, busy);
    let seen = world.get(BOB, PLACES).await;
    assert_eq!(
        seen["destinations"][0],
        json!({"id": "study", "name": "Study", "chosen": false, "busy": true})
    );
    let needed = (409, "music_destination_needed".to_owned());
    for command in [json!({"action": "pause"}), json!({"action": "next"}), play("evening")] {
        assert_eq!(world.refused(BOB, "POST", PLAYER, &command).await, needed, "{command}");
    }
    assert_eq!(
        world.get(BOB, PLAYER).await,
        json!({"playing": false}),
        "Bob sees what Ann plays"
    );
    assert!(world.service.plays_at("study"));

    world.ok(ANN, "PUT", PLACES, &place("kitchen")).await;
    assert!(!world.service.plays_at("study") && !world.service.plays_at("kitchen"));
    world.ok(BOB, "PUT", PLACES, &place("study")).await;
    world.ok(BOB, "POST", PLAYER, &play("evening")).await;
    world.ok(ANN, "POST", PLAYER, &play("evening")).await;
    world.ok(ANN, "DELETE", PLACES, &Value::Null).await;
    assert!(world.service.plays_at("study") && !world.service.plays_at("kitchen"));

    world.ok("owner", "PUT", READERS, &json!({"readers": [ANN]})).await;
    assert!(
        !world.service.plays_at("study"),
        "music went on after the owner took access away"
    );
    let missing = (404, "music_source_not_found".to_owned());
    assert_eq!(world.refused(BOB, "GET", PLAYER, &Value::Null).await, missing);
    world.ok(ANN, "PUT", PLACES, &place("study")).await;
}

#[tokio::test]
async fn a_lost_place_pauses_the_music_until_the_reader_asks_again() {
    let world = world().await;
    world.ok(ANN, "PUT", PLACES, &place("study")).await;
    world.ok(ANN, "POST", PLAYER, &play("evening")).await;
    world.service.loses("study");
    let gone = (409, "music_destination_gone".to_owned());
    assert_eq!(world.refused(ANN, "GET", PLAYER, &Value::Null).await, gone);
    assert!(!world.service.plays_at("kitchen"), "the music moved by itself");
    let places = world.get(ANN, PLACES).await;
    assert_eq!(
        (&places["lost"], places["destinations"].as_array().unwrap().len()),
        (&json!("Study"), 1)
    );

    world.service.brings_back_playing("study");
    assert_eq!(
        world.refused(ANN, "POST", PLAYER, &json!({"action": "next"})).await,
        gone
    );
    assert_eq!(world.get(ANN, PLAYER).await["playing"], json!(false));
    assert!(
        !world.service.plays_at("study"),
        "a place that came back went on by itself"
    );
    let now = world.ok(ANN, "POST", PLAYER, &json!({"action": "play"})).await;
    assert_eq!((&now["playing"], &now["item"]["id"]), (&json!(true), &json!(QUIET)));
    assert_eq!(world.get(ANN, PLACES).await.get("lost"), None);
}

#[tokio::test]
async fn a_service_in_trouble_says_so_and_changes_nothing() {
    let world = world().await;
    world.ok(ANN, "PUT", PLACES, &place("study")).await;
    for (trouble, status, code) in [
        (Trouble::Busy, 429, "music_busy"),
        (Trouble::Down, 503, "music_unreachable"),
        (Trouble::SignedOut, 409, "music_not_signed_in"),
    ] {
        world.service.suffers(trouble);
        let refusal = world.refused(ANN, "POST", PLAYER, &play("evening")).await;
        assert_eq!(refusal, (status, code.to_owned()));
        assert_eq!(
            world.refused(ANN, "PUT", PLACES, &place("kitchen")).await,
            (status, code.to_owned())
        );
    }
    world.service.is_well();
    assert_eq!(world.get(ANN, PLACES).await["destinations"][0]["chosen"], json!(true));
}

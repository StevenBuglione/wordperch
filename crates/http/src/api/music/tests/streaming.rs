use std::time::Duration;

use axum::http::StatusCode;
use futures_util::StreamExt as _;
use serde_json::{Value, json};
use wordperch_music_api::contract::{Provider as _, SONGS, wav};

use super::world::{ANN, BOB, World};

const READERS: &str = "admin/music/sources/hello-music/readers";
const TRACKS: &str = "me/music/hello-music/items?view=tracks";

async fn played(world: &World, path: &str, headers: &[(&str, &str)]) -> (StatusCode, Vec<(String, String)>, Vec<u8>) {
    let reply = world.reply(ANN, "GET", path, &Value::Null, headers).await;
    let status = reply.status();
    let known = ["content-type", "content-length", "content-range", "accept-ranges"];
    let shown = known.iter().filter_map(|name| {
        let value = reply.headers().get(*name)?.to_str().ok()?;
        Some(((*name).to_owned(), value.to_owned()))
    });
    let shown = shown.collect();
    let body = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    (status, shown, body.to_vec())
}

fn named<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.as_str())
}

#[tokio::test]
async fn a_track_is_sent_whole_or_in_the_part_asked_for() {
    let world = World::with("hello-music", &[ANN]).await;
    let page = world.get(ANN, TRACKS).await;
    let item = &page["items"][0];
    let song = SONGS.iter().find(|song| item["title"] == song.title).unwrap();
    let whole = wav(song);
    let length = whole.len();
    let path = format!(
        "me/music/hello-music/items/{}/audio",
        item["id"].as_str().unwrap().replace('/', "%2F")
    );

    let (status, headers, body) = played(&world, &path, &[]).await;
    assert_eq!((status, body.as_slice()), (StatusCode::OK, whole.as_slice()));
    assert_eq!(named(&headers, "content-type"), Some("audio/wav"));
    assert_eq!(named(&headers, "content-length"), Some(length.to_string().as_str()));
    assert_eq!(named(&headers, "accept-ranges"), Some("bytes"));
    assert_eq!(named(&headers, "content-range"), None);

    let last = length - 1;
    for (asked, from, to) in [
        ("bytes=0-1".to_owned(), 0, 1),
        ("bytes=100-".to_owned(), 100, last),
        ("bytes=-50".to_owned(), length - 50, last),
        (format!("bytes={last}-{}", length + 9), last, last),
        ("bytes=10-19,30-39".to_owned(), 10, 39),
    ] {
        let (status, headers, body) = played(&world, &path, &[("range", &asked)]).await;
        assert_eq!(status, StatusCode::PARTIAL_CONTENT, "{asked}");
        assert_eq!(body.as_slice(), whole.get(from..=to).unwrap(), "{asked}");
        let range = format!("bytes {from}-{to}/{length}");
        assert_eq!(named(&headers, "content-range"), Some(range.as_str()));
        assert_eq!(
            named(&headers, "content-length"),
            Some((to - from + 1).to_string().as_str())
        );
    }
    let beyond = format!("bytes={length}-");
    let (status, headers, body) = played(&world, &path, &[("range", &beyond)]).await;
    assert_eq!((status, body.len()), (StatusCode::RANGE_NOT_SATISFIABLE, 0));
    assert_eq!(
        named(&headers, "content-range"),
        Some(format!("bytes */{length}").as_str())
    );
    for odd in ["bytes=9-2", "songs=0-1", "bytes=x-"] {
        let (status, _, body) = played(&world, &path, &[("range", odd)]).await;
        assert_eq!((status, body.len()), (StatusCode::OK, length), "{odd}");
    }
    let changed = [("range", "bytes=5-9"), ("if-range", "\"another\"")];
    let (status, _, body) = played(&world, &path, &changed).await;
    assert_eq!(
        (status, body.len()),
        (StatusCode::OK, length),
        "a changed file is sent whole"
    );
}

#[tokio::test]
async fn a_dropped_or_refused_listener_ends_the_work() {
    let world = World::with("hello-music", &[ANN]).await;
    let path = format!(
        "me/music/hello-music/items/{}/audio",
        world.first("hello-music", "tracks").await.replace('/', "%2F")
    );
    let reply = world.reply(ANN, "GET", &path, &Value::Null, &[]).await;
    let mut body = reply.into_body().into_data_stream();
    body.next().await.unwrap().unwrap();
    assert_eq!(world.service.listeners(), 1);
    drop(body);
    ended(&world).await;

    let reply = world.reply(ANN, "GET", &path, &Value::Null, &[]).await;
    let mut body = reply.into_body().into_data_stream();
    world.ok("owner", "PUT", READERS, &json!({"readers": []})).await;
    let mut broken = false;
    while let Some(part) = body.next().await {
        broken |= part.is_err();
    }
    assert!(broken, "a reader whose access ended kept listening");
    drop(body);
    ended(&world).await;
}

async fn ended(world: &World) {
    let mut waited = 0;
    while world.service.listeners() > 0 {
        waited += 1;
        assert!(waited < 500, "the music is still being read");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn only_a_reader_the_owner_chose_can_list_or_play() {
    let world = World::with("hello-music", &[ANN]).await;
    let id = world.first("hello-music", "tracks").await.replace('/', "%2F");
    let missing = (404, "music_source_not_found".to_owned());
    for path in [
        TRACKS.to_owned(),
        format!("me/music/hello-music/items/{id}"),
        format!("me/music/hello-music/items/{id}/audio"),
        format!("me/music/hello-music/items/{id}/artwork"),
        "me/music/server/items?view=tracks".to_owned(),
        "me/music/nowhere/items?view=tracks".to_owned(),
    ] {
        assert_eq!(world.refused(BOB, "GET", &path, &Value::Null).await, missing, "{path}");
        assert_eq!(world.send("", "GET", &path, &Value::Null).await.0, 401, "{path}");
    }
    assert_eq!(world.get(BOB, "me/music").await, json!({"sources": []}));
    let sources = world.get(ANN, "me/music").await;
    assert_eq!(
        sources["sources"][0]["can"],
        json!({"streams": true, "controls": false, "lists": ["albums", "playlists", "tracks"], "searches": true,
               "artwork": false, "metadata": false, "destinations": false, "actions": []})
    );
    for (who, status) in [("", 403), (ANN, 403)] {
        assert_eq!(world.send(who, "GET", "admin/music", &Value::Null).await.0, status);
        assert_eq!(
            world.send(who, "PUT", READERS, &json!({"readers": [BOB]})).await.0,
            status
        );
    }
    let nowhere = "admin/music/sources/nowhere/readers";
    let nobody = world.refused("owner", "PUT", nowhere, &json!({"readers": [ANN]})).await;
    assert_eq!(nobody, missing);
    let shown = world
        .ok("owner", "PUT", READERS, &json!({"readers": [BOB, "stranger"]}))
        .await;
    let source = shown["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hello-music");
    assert_eq!(source.unwrap()["readers"], json!([BOB]));
    assert_eq!(world.refused(ANN, "GET", TRACKS, &Value::Null).await, missing);
}

#[tokio::test]
async fn what_a_source_leaves_out_is_refused_without_asking_it() {
    let world = World::with("hello-music", &[ANN]).await;
    let id = world.first("hello-music", "tracks").await.replace('/', "%2F");
    let asked = world.service.asked();
    let play = json!({"action": "play"});
    let place = json!({"destination": "study"});
    for (verb, path, body) in [
        ("GET", format!("items/{id}/artwork"), &Value::Null),
        ("GET", "player".to_owned(), &Value::Null),
        ("POST", "player".to_owned(), &play),
        ("GET", "destinations".to_owned(), &Value::Null),
        ("PUT", "destinations".to_owned(), &place),
        ("DELETE", "destinations".to_owned(), &Value::Null),
    ] {
        let path = format!("me/music/hello-music/{path}");
        let refusal = world.refused(ANN, verb, &path, body).await;
        assert_eq!(refusal, (409, "music_not_supported".to_owned()), "{verb} {path}");
    }
    assert_eq!(world.service.asked(), asked, "the service was asked anyway");
    for query in [
        "",
        "?view=songs",
        "?view=search",
        "?view=inside",
        "?view=tracks&limit=0",
        "?view=tracks&limit=101",
    ] {
        let path = format!("me/music/hello-music/items{query}");
        let refusal = world.refused(ANN, "GET", &path, &Value::Null).await;
        assert_eq!(refusal, (422, "invalid_music_request".to_owned()), "{query}");
    }
}

#[tokio::test]
async fn a_reader_with_many_tracks_open_leaves_the_last_places_to_others() {
    let world = World::with("hello-music", &[ANN]).await;
    let id = world.first("hello-music", "tracks").await.replace('/', "%2F");
    let path = format!("me/music/hello-music/items/{id}/audio");
    let places = &world.api.music.listeners;
    let mut own: Vec<_> = (0..10).map(|_| places.place(ANN).unwrap()).collect();
    let quiet = world.reply(ANN, "GET", &path, &Value::Null, &[]).await;
    assert_eq!(quiet.status(), StatusCode::OK);
    drop(quiet);
    let _others: Vec<_> = (0..40).map(|at| places.place(&at.to_string()).unwrap()).collect();
    let busy = world.reply(ANN, "GET", &path, &Value::Null, &[]).await;
    assert_eq!(busy.status(), StatusCode::TOO_MANY_REQUESTS);
    own.truncate(3);
    let again = world.reply(ANN, "GET", &path, &Value::Null, &[]).await;
    assert_eq!(again.status(), StatusCode::OK);
}

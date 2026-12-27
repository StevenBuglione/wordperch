use serde_json::{Value, json};

use super::world::{ANN, BOB, FILES, World};

const READS_WORDS: &str = r#"#!/bin/sh
read -r asked
case $asked in
*film-words*) printf '{"status":"done","result":{"kind":"film-words","files":[[{"start_ms":3000,"end_ms":4250,"text":"The lamp & the <sea>"}]]}}' ;;
*film-subtitles*) printf '{"status":"done","result":{"kind":"film-subtitles","tracks":[{"track":3,"language":"swe","name":null,"lines":[{"start_ms":1000,"end_ms":2500,"text":"Färjan?"}]}]}}' ;;
*) printf '{"status":"done","result":{"kind":"films","films":[null]}}' ;;
esac
"#;

struct Playing {
    play: Value,
    whole: String,
    file: String,
}

async fn playing() -> (World, Playing) {
    let world = World::having(&[("Tide (2020).mp4", b"a drawn film"), ("Tide (2020).srt", b"a line")]).await;
    let program = world.api.prepare.helper.as_ref().unwrap().program().to_owned();
    std::fs::write(program, READS_WORDS).unwrap();
    let shelf = world.get(ANN, "me/video").await;
    let work = shelf["works"][0]["work"].as_str().unwrap().to_owned();
    let play = world
        .ok(
            ANN,
            "POST",
            &format!("me/video/works/{work}/play"),
            &json!({"part": "main"}),
        )
        .await;
    let local = |address: &str| address.strip_prefix("api/v2/").unwrap().to_owned();
    let whole = local(play["address"].as_str().unwrap()).replace("main?", "main/subtitles?");
    let file = local(play["subtitles"][0]["address"].as_str().unwrap());
    (world, Playing { play, whole, file })
}

fn inside() -> Value {
    json!({"id": "3", "language": "swe",
        "lines": [{"startMs": 1000, "endMs": 2500, "text": "Färjan?"}]})
}

fn beside() -> Value {
    json!({"id": "file-0", "language": "en",
        "lines": [{"startMs": 3000, "endMs": 4250, "text": "The lamp & the <sea>"}]})
}

#[tokio::test]
async fn files_beside_a_film_follow_the_subtitles_inside_it() {
    let (world, playing) = playing().await;
    let told = &playing.play["subtitles"];
    assert_eq!(told.as_array().unwrap().len(), 1);
    assert_eq!((&told[0]["id"], &told[0]["language"]), (&json!("file-0"), &json!("en")));
    assert_eq!(
        world.get("", &playing.whole).await,
        json!({"tracks": [inside(), beside()]})
    );
}

#[tokio::test]
async fn a_file_is_sent_as_webvtt_with_the_films_ticket_only() {
    let (world, playing) = playing().await;
    let reply = world.reply("", "GET", &playing.file, &Value::Null, &[]).await;
    assert_eq!(reply.status().as_u16(), 200);
    assert_eq!(reply.headers()["content-type"], "text/vtt; charset=utf-8");
    let text = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    assert_eq!(
        text,
        "WEBVTT\n\n00:00:03.000 --> 00:00:04.250\nThe lamp &amp; the &lt;sea&gt;\n"
    );
    let status = async |path: &str| world.send("", "GET", path, &Value::Null).await.0;
    assert_eq!(status("play/main/subtitles/file-0").await, 401);
    assert_eq!(status(&playing.file.replace("file-0", "file-1")).await, 404);
    assert_eq!(status(&playing.file.replace("file-0", "3")).await, 404);
    assert_eq!(status(&playing.file.replace("main", "other")).await, 404);
    let ended = format!("me/video/plays/{}", playing.play["play"].as_str().unwrap());
    assert_eq!(world.send(ANN, "DELETE", &ended, &Value::Null).await.0, 204);
    assert_eq!(status(&playing.file).await, 404);
}

#[tokio::test]
async fn subtitles_end_with_the_right_to_watch_the_film() {
    let (world, playing) = playing().await;
    let readers = format!("admin/video/sources/{FILES}/readers");
    world.ok(ANN, "PUT", &readers, &json!({"readers": [BOB]})).await;
    let status = async |path: &str| world.send("", "GET", path, &Value::Null).await.0;
    assert_eq!(status(&playing.file).await, 404);
    assert_eq!(status(&playing.whole).await, 404);
}

#[tokio::test]
async fn a_file_that_changed_or_went_since_the_film_began_is_left_out() {
    let (world, playing) = playing().await;
    world.put("Tide (2020).srt", b"quite another line");
    assert_eq!(world.get("", &playing.whole).await, json!({"tracks": [inside()]}));
    let reply = world.reply("", "GET", &playing.file, &Value::Null, &[]).await;
    assert_eq!(reply.status().as_u16(), 200, "a player must not stop for it");
    let text = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    assert_eq!(text, "WEBVTT\n");
}

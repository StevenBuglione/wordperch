use serde_json::{Value, json};

use super::world::{ANN, BOB, TV, World};
use crate::api::audiobooks::scanning::Rounds;

#[tokio::test]
async fn an_audiobook_is_listed_with_its_parts_and_chapters() {
    let world = World::new().await;
    let (id, book) = world.book().await;
    let shown = &book["audiobook"];
    assert_eq!(shown["title"], json!("The Tide"));
    assert_eq!(shown["authors"], json!(["A. Writer"]));
    assert_eq!(shown["narrator"], json!("N. Reader"));
    assert_eq!(shown["state"], json!("ready"));
    assert_eq!(shown["lengthMs"], json!(120_000));
    assert_eq!(shown["place"], Value::Null);
    assert_eq!(
        book["parts"],
        json!([
            {"mediaType": "audio/mpeg", "bytes": 1000, "lengthMs": 60_000},
            {"mediaType": "audio/mpeg", "bytes": 200_000, "lengthMs": 60_000},
        ])
    );
    assert_eq!(book["chapters"].as_array().unwrap().len(), 2);
    for path in ["me/audiobooks", &format!("me/audiobooks/{id}")] {
        let on_the_tv = world.get(TV, &format!("display/{path}")).await;
        assert_eq!(on_the_tv, world.get(ANN, path).await);
    }
    let none = world.get(ANN, "me/audiobooks?offset=1&limit=1").await;
    assert_eq!(none, json!({"audiobooks": [], "total": 1}));
    let wrong = world.ask(ANN, "me/audiobooks?limit=0").await;
    assert_eq!(wrong.code(), (400, "invalid_audiobook_request".to_owned()));
}

#[tokio::test]
async fn a_part_is_sent_as_it_is_and_starts_anywhere() {
    let world = World::new().await;
    let (id, _) = world.book().await;
    let whole: Vec<u8> = (0..=255).cycle().take(200_000).collect();
    for (who, path) in [
        (ANN, format!("me/audiobooks/{id}/parts/1")),
        (TV, format!("display/me/audiobooks/{id}/parts/1")),
    ] {
        let all = world.ask(who, &path).await;
        assert_eq!(all.status, 200);
        assert_eq!(all.header("content-type"), "audio/mpeg");
        assert_eq!(all.header("accept-ranges"), "bytes");
        assert!(all.bytes == whole);
        let middle = world
            .send(who, "GET", &path, &Value::Null, &[("range", "bytes=70000-150000")])
            .await;
        assert_eq!(middle.status, 206);
        assert_eq!(middle.header("content-range"), "bytes 70000-150000/200000");
        assert!(middle.bytes == whole[70_000..=150_000]);
        let tag = all.header("etag").to_owned();
        let range = |tag: &'static str| [("range", "bytes=-5"), ("if-range", tag)];
        let same = [("range", "bytes=-5"), ("if-range", tag.as_str())];
        let same = world.send(who, "GET", &path, &Value::Null, &same).await;
        assert_eq!((same.status, same.bytes.len()), (206, 5));
        let other = world.send(who, "GET", &path, &Value::Null, &range("\"other\"")).await;
        assert_eq!((other.status, other.bytes.len()), (200, 200_000));
        let outside = [("range", "bytes=200000-")];
        let outside = world.send(who, "GET", &path, &Value::Null, &outside).await;
        assert_eq!(outside.status, 416);
        assert_eq!(outside.header("content-range"), "bytes */200000");
    }
    let missing = world.ask(ANN, &format!("me/audiobooks/{id}/parts/2")).await;
    assert_eq!(missing.code(), (404, "audiobook_not_found".to_owned()));
}

#[tokio::test]
async fn a_file_that_changed_is_not_played_as_the_old_one() {
    let world = World::new().await;
    let (id, old) = world.book().await;
    world.put("Tide/2.mp3", b"another recording");
    let path = format!("me/audiobooks/{id}/parts/1");
    let answer = world.ask(ANN, &path).await;
    assert_eq!(answer.code(), (409, "audiobook_changed".to_owned()));
    let (same, new) = world.renewed(&old).await;
    assert_eq!(same, id);
    assert_ne!(new["version"], old["version"]);
    assert_eq!(world.ask(ANN, &path).await.bytes, b"another recording");
}

#[tokio::test]
async fn a_file_that_went_away_has_its_library_looked_at_when_someone_plays_it() {
    let world = World::new().await;
    let (id, old) = world.book().await;
    world.take("Tide/2.mp3");
    let answer = world.ask(ANN, &format!("me/audiobooks/{id}/parts/1")).await;
    assert_eq!(answer.code(), (409, "audiobook_changed".to_owned()));
    let (_, new) = world.renewed(&old).await;
    assert_eq!(new["parts"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_new_library_is_looked_at_on_the_next_round() {
    let world = World::new().await;
    let mut rounds = Rounds::default();
    assert!(!rounds.look(&world.api).await);
    let before = world.get(ANN, "me/audiobooks").await["total"].clone();
    world.put("Ice/1.mp3", &[3; 1000]);
    world.connect("More", "Lamps/1.mp3", &[4; 1000]);
    assert!(!rounds.look(&world.api).await);
    let after = world.get(ANN, "me/audiobooks").await["total"].clone();
    assert_eq!((before, after), (json!(1), json!(2)));
    for _ in 0..4 {
        assert!(!rounds.look(&world.api).await);
    }
    assert_eq!(world.get(ANN, "me/audiobooks").await["total"], json!(3));
}

#[tokio::test]
async fn a_cover_is_drawn_once_for_each_size() {
    let world = World::new().await;
    let (id, _) = world.book().await;
    for size in ["", "?size=64", "?size=640"] {
        let cover = world.ask(ANN, &format!("me/audiobooks/{id}/cover{size}")).await;
        assert_eq!((cover.status, cover.header("content-type")), (200, "image/jpeg"));
        assert_eq!(cover.bytes, b"drawn");
    }
    let kept = std::fs::read_dir(world.api.prepare.dirs.audiobook_covers()).unwrap();
    assert_eq!(kept.count(), 2);
}

#[tokio::test]
async fn only_readers_who_may_open_the_library_find_its_audiobooks() {
    let world = World::new().await;
    let (id, _) = world.book().await;
    world.limit(BOB, &["c1"]);
    assert_eq!(world.get(BOB, "me/audiobooks").await["total"], json!(0));
    for path in ["", "/cover", "/parts/0", "/place"] {
        let path = format!("me/audiobooks/{id}{path}");
        let hidden = world.ask(BOB, &path).await;
        assert_eq!(hidden.code(), (404, "audiobook_not_found".to_owned()), "{path}");
        for (who, path) in [("", path.clone()), (TV, path.clone()), (ANN, format!("display/{path}"))] {
            assert_eq!(world.ask(who, &path).await.status, 401, "{who} {path}");
        }
    }
}

#[tokio::test]
async fn your_own_downloads_stop_your_playing_only_on_a_busy_server() {
    let world = World::new().await;
    let (id, _) = world.book().await;
    let path = format!("me/audiobooks/{id}/parts/0");
    let places = &world.api.audiobooks.listeners;
    let mut downloads: Vec<_> = (0..10).map(|_| places.place(ANN).unwrap()).collect();
    assert_eq!(world.ask(ANN, &path).await.status, 200);
    let _others: Vec<_> = (0..40).map(|at| places.place(&at.to_string()).unwrap()).collect();
    let refused = world.ask(ANN, &path).await;
    assert_eq!(refused.code(), (429, "audiobooks_busy".to_owned()));
    assert_eq!(refused.header("retry-after"), "5");
    let on_the_tv = world.ask(TV, &format!("display/{path}")).await;
    assert_eq!(on_the_tv.status, 429, "a TV counts for the reader it is paired with");
    assert_eq!(world.ask(BOB, &path).await.status, 200);
    downloads.truncate(3);
    assert_eq!(world.ask(ANN, &path).await.status, 200);
}

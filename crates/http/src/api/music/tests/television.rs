use axum::http::{Method, header};
use serde_json::{Value, json};
use wordperch_testkit::music::QUIET;

use super::super::route;
use super::world::{ANN, BOB, BOOK, FILES, TV, World};

const SOURCE: &str = "display/me/music/hello-remote";

fn music() -> String {
    format!("display/me/books/{BOOK}/music")
}

#[tokio::test]
async fn a_tv_is_shown_what_its_reader_may_play() {
    let world = World::with("hello-remote", &[ANN]).await;
    let mine = world.get(ANN, "me/music").await;
    assert_eq!(mine["sources"][0]["id"], json!("hello-remote"));
    assert_eq!(world.get(TV, "display/me/music").await, mine);
    for path in ["items?view=playlists", "items/evening", "player", "destinations"] {
        let shown = world.get(TV, &format!("{SOURCE}/{path}")).await;
        assert_eq!(
            shown,
            world.get(ANN, &format!("me/music/hello-remote/{path}")).await,
            "{path}"
        );
    }

    let readers = json!({"readers": [BOB]});
    let access = "admin/music/sources/hello-remote/readers";
    world.ok("owner", "PUT", access, &readers).await;
    assert_eq!(world.get(TV, "display/me/music").await, json!({"sources": []}));
    let (status, _) = world
        .send(TV, "GET", &format!("{SOURCE}/items/evening"), &Value::Null)
        .await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn a_tv_chooses_and_follows_its_readers_music() {
    let world = World::with("hello-remote", &[ANN]).await;
    let evening = json!({"set": "music", "source": "hello-remote", "item": "evening", "on": true});
    let chosen = world.ok(TV, "PUT", &music(), &evening).await;
    let quiet = json!({"set": "music", "source": "hello-remote", "item": QUIET, "edition": "e1", "chapters": ["two"]});
    world.ok(ANN, "PUT", &format!("me/books/{BOOK}/music"), &quiet).await;
    let shown = world.get(TV, &format!("{}?edition=e1", music())).await;
    assert_eq!(shown["book"], chosen["book"]);
    assert_eq!(shown["chapters"][0]["music"]["item"], json!(QUIET));
    assert_eq!(
        shown,
        world.get(ANN, &format!("me/books/{BOOK}/music?edition=e1")).await
    );
    let other = world.get(BOB, &format!("me/books/{BOOK}/music")).await;
    assert_eq!(other, json!({"on": false, "chapters": []}));

    let study = json!({"destination": "study"});
    world.ok(TV, "PUT", &format!("{SOURCE}/destinations"), &study).await;
    let play = json!({"action": "play", "item": "evening"});
    world.ok(TV, "POST", &format!("{SOURCE}/player"), &play).await;
    let step = json!({"edition": "e1", "from": "one", "to": "two"});
    let moved = world.ok(TV, "POST", &format!("{}/chapter", music()), &step).await;
    assert_eq!((&moved["changed"], &moved["started"]), (&json!(true), &json!(true)));
    world
        .ok(TV, "DELETE", &format!("{SOURCE}/destinations"), &Value::Null)
        .await;
}

#[tokio::test]
async fn a_tv_never_looks_after_the_music() {
    let world = World::with("hello-remote", &[ANN]).await;
    let readers = json!({"readers": [ANN]});
    let access = "admin/music/sources/hello-remote/readers";
    assert_eq!(world.refused(TV, "GET", "admin/music", &Value::Null).await.0, 403);
    assert_eq!(world.refused(TV, "PUT", access, &readers).await.0, 403);
    for (verb, path) in [(Method::GET, "admin/music"), (Method::PUT, access)] {
        assert!(route(&verb, path).is_some() && route(&verb, &format!("display/{path}")).is_none());
    }
    let folders = format!("admin/plugins/{FILES}/folders");
    assert_eq!(world.refused(TV, "GET", &folders, &Value::Null).await.0, 403);
}

#[tokio::test]
async fn music_on_a_tv_needs_a_paired_tv() {
    let world = World::with("hello-remote", &[ANN]).await;
    let routes = [
        ("GET", "display/me/music".to_owned()),
        ("GET", format!("{SOURCE}/items?view=playlists")),
        ("GET", format!("{SOURCE}/items/evening/artwork")),
        ("GET", format!("{SOURCE}/items/evening/audio")),
        ("GET", format!("{SOURCE}/player")),
        ("GET", music()),
    ];
    let before = world.reply(TV, "GET", "me/music", &Value::Null, &[]).await;
    assert_eq!(before.status(), 401, "a TV's cookie opens only the TV's routes");
    let store = world.api.store().unwrap();
    let removed = store.write(|tx| -> wordperch_store::Result<()> {
        tx.execute("DELETE FROM display_device", [])?;
        Ok(())
    });
    removed.unwrap();
    for (verb, path) in routes {
        for who in ["", ANN, TV] {
            let reply = world
                .reply(who, verb, &path, &Value::Null, &[(header::ACCEPT.as_str(), "*/*")])
                .await;
            assert_eq!(reply.status(), 401, "{who:?} {path}");
        }
    }
}

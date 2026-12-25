use serde_json::{Value, json};
use wordperch_testkit::music::QUIET;

use super::world::{ANN, BOB, BOOK, FILES, TV, World};

const SOURCE: &str = "hello-remote";

fn on_the_tv(path: &str) -> String {
    format!("display/{path}")
}

async fn world() -> World {
    let world = World::with(SOURCE, &[ANN]).await;
    let study = json!({"destination": "study"});
    let places = format!("me/music/{SOURCE}/destinations");
    world.ok(ANN, "PUT", &places, &study).await;
    world
}

#[tokio::test]
async fn a_paired_tv_plays_its_readers_music_where_they_chose() {
    let world = world().await;
    assert_eq!(
        world.get(TV, "display/me/music").await,
        world.get(ANN, "me/music").await
    );
    let shelf = format!("me/music/{SOURCE}/items?view=playlists");
    assert_eq!(world.get(TV, &on_the_tv(&shelf)).await, world.get(ANN, &shelf).await);
    let places = format!("me/music/{SOURCE}/destinations");
    assert_eq!(world.get(TV, &on_the_tv(&places)).await, world.get(ANN, &places).await);
    let player = format!("me/music/{SOURCE}/player");
    let play = json!({"action": "play", "item": "evening"});
    let now = world.ok(TV, "POST", &on_the_tv(&player), &play).await;
    assert_eq!((&now["playing"], &now["item"]["id"]), (&json!(true), &json!("evening")));
    assert_eq!(world.get(ANN, &player).await["playing"], json!(true));
    let paused = world
        .ok(TV, "POST", &on_the_tv(&player), &json!({"action": "pause"}))
        .await;
    assert_eq!(paused["playing"], json!(false));
}

#[tokio::test]
async fn a_paired_tv_changes_the_music_of_a_book() {
    let world = world().await;
    let path = format!("me/books/{BOOK}/music");
    let pick = |item: &str| json!({"set": "music", "source": SOURCE, "item": item, "edition": "e1", "on": true});
    let mut second = pick(QUIET);
    second["chapters"] = json!(["two"]);
    world.ok(TV, "PUT", &on_the_tv(&path), &pick("evening")).await;
    world.ok(TV, "PUT", &on_the_tv(&path), &second).await;
    let shown = format!("{path}?edition=e1");
    let chosen = world.get(ANN, &shown).await;
    assert_eq!(chosen["book"]["item"], json!("evening"));
    assert_eq!(world.get(TV, &on_the_tv(&shown)).await, chosen);
    let step = json!({"edition": "e1", "from": "one", "to": "two"});
    let moved = world
        .ok(TV, "POST", &on_the_tv(&format!("{path}/chapter")), &step)
        .await;
    assert_eq!(moved["music"]["item"], json!(QUIET));
}

#[tokio::test]
async fn a_tv_reaches_music_only_with_its_own_session_and_its_readers_leave() {
    let world = world().await;
    let nobody = (401, "sign_in_required".to_owned());
    for who in ["", ANN, BOB] {
        let answer = world.refused(who, "GET", "display/me/music", &Value::Null).await;
        assert_eq!(answer, nobody, "{who}");
    }
    let phone = world.refused(TV, "GET", "me/music", &Value::Null).await;
    assert_eq!(phone, nobody);
    assert!(
        world
            .offers(TV, "GET", &format!("display/me/music/{SOURCE}/destinations"))
            .await
    );
    for (verb, path) in [
        ("DELETE", format!("display/me/music/{SOURCE}/destinations")),
        ("PUT", format!("display/me/music/{SOURCE}/destinations")),
        ("GET", "display/admin/music".to_owned()),
    ] {
        assert!(!world.offers(TV, verb, &path).await, "{verb} {path}");
    }
    let other = format!("display/me/music/{FILES}/items?view=albums");
    let unknown = world.refused(TV, "GET", &other, &Value::Null).await;
    assert_eq!(unknown, (404, "music_source_not_found".to_owned()));
    let readers = format!("admin/music/sources/{SOURCE}/readers");
    world.ok("owner", "PUT", &readers, &json!({"readers": []})).await;
    assert_eq!(world.get(TV, "display/me/music").await, json!({"sources": []}));
}

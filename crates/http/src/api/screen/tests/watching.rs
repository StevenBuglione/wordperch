use axum::http::Method;
use serde_json::{Value, json};

use super::super::index;
use super::super::{Route, route};
use super::world::{ANN, BOB, BOOK, FILES, TV, World};

const FILM: &[u8] = include_bytes!("../../../../../../tests/fixtures/films/tide.mp4");
const PICTURE: &[u8] = include_bytes!("../../../../../../tests/fixtures/covers/stays-pale-picture.jpg");
const STORY: &str = "Drama\nA keeper waits for the tide.";

async fn world() -> (World, String) {
    let world = World::having(&[
        ("The Tide (2020).mp4", FILM),
        ("The Tide (2020).txt", STORY.as_bytes()),
        ("The Tide (2020).jpg", PICTURE),
        ("Anchor (1999).mp4", b"not really a film"),
    ])
    .await;
    let shelf = world.get(ANN, "me/video").await;
    let work = shelf["works"][1]["work"].as_str().unwrap().to_owned();
    (world, work)
}

fn titles(answer: &Value) -> Vec<&str> {
    let works = answer["works"].as_array().unwrap();
    works.iter().map(|work| work["title"].as_str().unwrap()).collect()
}

async fn play(world: &World, who: &str, work: &str) -> Value {
    let own = if who == TV { "display/me" } else { "me" };
    let path = format!("{own}/video/works/{work}/play");
    world.ok(who, "POST", &path, &json!({"part": "main"})).await
}

async fn report(world: &World, who: &str, play: &Value, at: i64) {
    let own = if who == TV { "display/me" } else { "me" };
    let path = format!("{own}/video/plays/{}/report", play["play"].as_str().unwrap());
    let body = json!({"positionMs": at, "durationMs": 6_000_000});
    assert_eq!(world.send(who, "POST", &path, &body).await.0, 204);
}

#[test]
fn a_shared_screen_has_no_history_and_changes_nothing_about_itself() {
    for (method, local) in [
        (Method::GET, "me/video/history"),
        (Method::DELETE, "me/video/history"),
        (Method::PUT, "me/video/works/w/off-tv"),
        (Method::GET, "me/video/works/w/artwork/poster"),
        (Method::GET, "me/video/works/w/artwork/cover"),
        (Method::POST, "me/video/plays/p/report"),
        (Method::DELETE, "me/video/plays/p"),
    ] {
        assert!(
            matches!(route(&method, local), Some(Route::Watch(_))),
            "{method} {local}"
        );
    }
    for (method, local) in [
        (Method::GET, "display/me/video/history"),
        (Method::PUT, "display/me/video/works/w/off-tv"),
        (Method::GET, "me/video/plays/p"),
        (Method::DELETE, "me/video/plays/p/report"),
        (Method::GET, "me/video/works/w/x/y"),
    ] {
        assert!(route(&method, local).is_none(), "{method} {local}");
    }
}

#[tokio::test]
async fn a_server_without_films_says_so_and_nothing_else() {
    let world = World::new().await;
    let nothing = json!({"films": false, "series": false, "works": []});
    assert_eq!(world.get(ANN, "me/video").await, nothing);
    assert_eq!(world.get(TV, "display/me/video").await, nothing);
    assert_eq!(world.get(ANN, "me/video/continue").await, json!({"works": []}));
}

#[tokio::test]
async fn a_film_has_a_place_on_the_shelf_and_a_page() {
    let (world, work) = world().await;
    let shelf = world.get(ANN, "me/video").await;
    assert_eq!(titles(&shelf), ["Anchor", "The Tide"]);
    assert_eq!((&shelf["films"], &shelf["series"]), (&json!(true), &json!(false)));
    let first = world.get(ANN, "me/video?limit=1").await;
    assert_eq!(titles(&first), ["Anchor"]);
    let after = first["after"]
        .as_str()
        .unwrap()
        .replace('\u{1f}', "%1F")
        .replace(' ', "%20");
    let second = world.get(ANN, &format!("me/video?limit=1&after={after}")).await;
    assert_eq!(titles(&second), ["The Tide"]);
    assert_eq!(world.send(ANN, "GET", "me/video?kind=song", &Value::Null).await.0, 400);
    assert_eq!(titles(&world.get(ANN, "me/video?query=tid").await), ["The Tide"]);
    let none = world.get(TV, "display/me/video?query=lantern").await;
    assert_eq!((titles(&none), &none["films"]), (vec![], &json!(true)));
    let long = format!("me/video?query={}", "a".repeat(101));
    assert_eq!(world.send(ANN, "GET", &long, &Value::Null).await.0, 400);

    let link = json!({"book": BOOK, "about": "book", "film": {"relation": "adaptation", "film": work}});
    world.ok(ANN, "POST", "admin/screen/links", &link).await;
    let page = world.get(TV, &format!("display/me/video/works/{work}")).await;
    assert_eq!(page["summary"], "A keeper waits for the tide.");
    assert_eq!(page["genres"], json!(["Drama"]));
    assert_eq!(page["books"][0]["book"], BOOK);
    assert_eq!(page["books"][0]["title"], "The Lantern");
    assert_eq!(page["card"]["durationMs"], 6000);
    assert_eq!(
        (&page["file"]["mediaType"], &page["file"]["width"]),
        (&json!("video/mp4"), &json!(96))
    );
    assert_eq!(page["marks"].as_array().unwrap().len(), 2);
    let shown = world.get(TV, &format!("display/me/books/{BOOK}/screen")).await;
    let film = &shown["films"][0];
    assert_eq!(
        (&film["watchable"], &film["pictures"][0]["kind"]),
        (&json!(true), &json!("backdrop"))
    );
    assert!(
        film.get("summary").is_none(),
        "a book's page never tells what happens in its film"
    );

    let version = page["card"]["pictures"][0]["version"].as_str().unwrap();
    let path = format!("display/me/video/works/{work}/artwork/backdrop");
    for (query, kept) in [
        (format!("?width=200&v={version}"), true),
        ("?v=other".to_owned(), false),
    ] {
        let reply = world
            .reply(TV, "GET", &format!("{path}{query}"), &Value::Null, &[])
            .await;
        assert_eq!(reply.status(), 200);
        let header = reply.headers()["cache-control"].to_str().unwrap();
        assert_eq!(header.contains("immutable"), kept, "{header}");
        assert_eq!(reply.headers()["content-type"], "image/jpeg");
    }
    assert_eq!(
        world
            .refused(BOB, "GET", &path.replace("display/", ""), &Value::Null)
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn a_film_goes_on_where_it_was_left_on_any_device() {
    let (world, work) = world().await;
    let tv = play(&world, TV, &work).await;
    assert_eq!((&tv["startMs"], &tv["durationMs"]), (&json!(0), &json!(6000)));
    report(&world, TV, &tv, 3_000_000).await;
    let going = world.get(ANN, "me/video/continue").await;
    let place = &going["works"][0]["place"];
    assert_eq!(
        (&place["positionMs"], &place["device"]),
        (&json!(3_000_000), &json!("Living room"))
    );
    assert_eq!(going["lastWatchedAt"], place["changedAt"]);
    assert_eq!(titles(&world.get(TV, "display/me/video/continue").await), ["The Tide"]);
    let page = format!("me/video/works/{work}");
    let on_phone = world.get(ANN, &page).await;
    assert_eq!(on_phone["card"]["place"]["device"], "Living room");
    let on_tv = world.get(TV, &format!("display/{page}")).await;
    assert_eq!(on_tv["card"]["place"]["positionMs"], 3_000_000);
    assert!(
        on_tv["card"]["place"]["device"].is_null(),
        "the TV it stopped on doesn't name itself"
    );

    let phone = play(&world, ANN, &work).await;
    assert_eq!(phone["startMs"], 3_000_000);
    report(&world, ANN, &phone, 4_000_000).await;
    report(&world, TV, &tv, 3_000_000).await;
    let going = world.get(ANN, "me/video/continue").await;
    assert_eq!(
        going["works"][0]["place"]["positionMs"], 4_000_000,
        "the paused TV moves nothing"
    );

    let own = format!("me/video/plays/{}/report", tv["play"].as_str().unwrap());
    let theirs = world.refused(ANN, "POST", &own, &json!({"positionMs": 1})).await;
    assert_eq!(theirs, (404, "video_not_found".to_owned()));
    let ended = format!("display/me/video/plays/{}", tv["play"].as_str().unwrap());
    assert_eq!(world.send(TV, "DELETE", &ended, &Value::Null).await.0, 204);
    let address = tv["address"].as_str().unwrap().strip_prefix("api/v2/").unwrap();
    assert_eq!(world.send("", "GET", address, &Value::Null).await.0, 404);

    let other = world.get(ANN, "me/video").await["works"][0]["work"].clone();
    let anchor = play(&world, ANN, other.as_str().unwrap()).await;
    report(&world, ANN, &anchor, 3_000_000).await;
    let set = "UPDATE watch_places SET changed_at=changed_at-60 WHERE work=?";
    world.db.execute(set, [other.as_str().unwrap()]).unwrap();
    report(&world, ANN, &phone, 5_900_000).await;
    let left = world.get(ANN, "me/video/continue").await;
    assert_eq!(titles(&left), ["Anchor"]);
    assert!(
        left["lastWatchedAt"].is_null(),
        "the last film they watched is finished"
    );
    for forgets in [
        "DELETE FROM watch_places WHERE work=?",
        "DELETE FROM watch_history WHERE work=?",
    ] {
        world.db.execute(forgets, [other.as_str().unwrap()]).unwrap();
    }
    assert_eq!(world.get(ANN, "me/video/continue").await, json!({"works": []}));
    let history = world.get(ANN, "me/video/history").await;
    assert_eq!(history["watched"].as_array().unwrap().len(), 2);
    assert_eq!(world.send(ANN, "DELETE", "me/video/history", &Value::Null).await.0, 204);
    assert_eq!(world.get(ANN, "me/video/history").await, json!({"watched": []}));
    let reading: i64 = world
        .db
        .query_row("SELECT count(*) FROM reading_checkpoint", [], |row| row.get(0))
        .unwrap();
    assert_eq!(reading, 0, "a film never moves a place in a book");
}

#[tokio::test]
async fn a_film_that_went_away_comes_back_with_its_place() {
    let (world, work) = world().await;
    let playing = play(&world, TV, &work).await;
    report(&world, TV, &playing, 3_000_000).await;
    let film = world.films().join("The Tide (2020).mp4");
    let aside = world.api.config.shared.join("aside");
    std::fs::rename(&film, &aside).unwrap();
    let again = format!("admin/plugins/{FILES}/look");
    assert_eq!(world.send(ANN, "POST", &again, &Value::Null).await.0, 202);
    world.look().await;
    assert_eq!(
        titles(&world.get(TV, "display/me/video/continue").await),
        Vec::<&str>::new()
    );
    std::fs::rename(&aside, &film).unwrap();
    let path = format!("display/me/video/works/{work}/play");
    let refused = world.refused(TV, "POST", &path, &json!({"part": "main"})).await;
    assert_eq!(refused, (404, "video_not_found".to_owned()));
    world.look().await;
    assert_eq!(play(&world, TV, &work).await["startMs"], 3_000_000);
}

#[tokio::test]
async fn a_film_kept_off_the_tv_is_gone_from_it_and_a_folder_from_whom_it_is_kept() {
    let (world, work) = world().await;
    let off = format!("me/video/works/{work}/off-tv");
    let tv = play(&world, TV, &work).await;
    assert_eq!(world.send(ANN, "PUT", &off, &json!({"offTv": true})).await.0, 204);
    assert_eq!(titles(&world.get(TV, "display/me/video").await), ["Anchor"]);
    let address = tv["address"].as_str().unwrap().strip_prefix("api/v2/").unwrap();
    assert_eq!(
        world.send("", "GET", address, &Value::Null).await.0,
        404,
        "it stops there too"
    );
    let page = world.get(ANN, &format!("me/video/works/{work}")).await;
    assert_eq!(page["offTv"], true);
    assert_eq!(world.send(ANN, "PUT", &off, &json!({"offTv": false})).await.0, 204);
    assert_eq!(titles(&world.get(TV, "display/me/video").await).len(), 2);

    let watched = format!("me/video/works/{work}/watched");
    assert_eq!(world.send(ANN, "PUT", &watched, &json!({"watched": true})).await.0, 204);
    let page = world.get(ANN, &format!("me/video/works/{work}")).await;
    assert_eq!(page["card"]["place"]["watched"], true);
    assert_eq!(world.send(BOB, "PUT", &watched, &json!({"watched": true})).await.0, 404);

    let section = world.get(ANN, "admin/video").await["sources"][0]["sections"][0].clone();
    assert_eq!(section["readers"], json!([ANN]));
    let readers = format!("admin/video/sources/{FILES}/readers");
    let both = json!({"readers": [ANN, BOB], "section": section["id"]});
    world.ok(ANN, "PUT", &readers, &both).await;
    assert_eq!(titles(&world.get(BOB, "me/video").await).len(), 2);
    let nowhere = json!({"readers": [ANN], "section": "nowhere"});
    assert_eq!(world.send(ANN, "PUT", &readers, &nowhere).await.0, 404);
    index::everything(&world.api).await.ok().unwrap();
    assert_eq!(titles(&world.get(BOB, "me/video").await).len(), 2);
}

const READS_LINES: &str = r#"#!/bin/sh
read -r asked
case $asked in
*film-subtitles*) printf '{"status":"done","result":{"kind":"film-subtitles","tracks":[{"track":3,"language":"eng","name":null,"lines":[{"start_ms":1000,"end_ms":2500,"text":"Is that the ferry?"}]}]}}' ;;
*) printf '{"status":"done","result":{"kind":"films","films":[null]}}' ;;
esac
"#;

#[tokio::test]
async fn the_subtitles_of_what_plays_are_sent_with_its_ticket_and_end_with_it() {
    let (world, work) = world().await;
    let program = world.api.prepare.helper.as_ref().unwrap().program().to_owned();
    std::fs::write(program, READS_LINES).unwrap();
    let playing = play(&world, ANN, &work).await;
    let whole = playing["address"].as_str().unwrap().strip_prefix("api/v2/").unwrap();
    let address = &whole.replace("main?", "main/subtitles?");
    let lines = json!([{"startMs": 1000, "endMs": 2500, "text": "Is that the ferry?"}]);
    assert_eq!(
        world.get("", address).await,
        json!({"tracks": [{"id": "3", "language": "eng", "lines": lines}]})
    );
    assert_eq!(world.send("", "GET", "play/main/subtitles", &Value::Null).await.0, 401);
    let other = address.replace("main", "other");
    assert_eq!(world.send("", "GET", &other, &Value::Null).await.0, 404);
    let ended = format!("me/video/plays/{}", playing["play"].as_str().unwrap());
    assert_eq!(world.send(ANN, "DELETE", &ended, &Value::Null).await.0, 204);
    assert_eq!(world.send("", "GET", address, &Value::Null).await.0, 404);
}

use axum::http::Method;
use serde_json::{Value, json};

use super::super::{Route, route};
use super::world::{ANN, BOB, BOOK, World};

const LINKS: &str = "admin/screen/links";

fn typed(title: &str, year: i64, imdb: &str) -> Value {
    json!({
        "relation": "adaptation",
        "named": {"kind": "film", "title": title, "year": year, "identifiers": [{"kind": "imdb", "value": imdb}]},
    })
}

fn about(about: &str, film: &Value) -> Value {
    json!({"book": BOOK, "about": about, "film": film})
}

#[test]
fn only_what_is_offered_has_a_route() {
    assert!(matches!(route(&Method::GET, "admin/screen/links"), Some(Route::Links)));
    assert!(matches!(
        route(&Method::GET, "display/me/video/trailers"),
        Some(Route::Trailers)
    ));
    for (method, local) in [
        (Method::GET, "me/video/trailers"),
        (Method::GET, "me/video/works/w/play"),
        (Method::POST, "play/main"),
        (Method::GET, "play/a/b"),
        (Method::DELETE, "admin/video/sources/x/readers"),
        (Method::GET, "display/admin/video"),
    ] {
        assert!(route(&method, local).is_none(), "{method} {local}");
    }
}

#[tokio::test]
async fn an_admin_links_changes_and_removes_a_film_that_nobody_has() {
    let world = World::new().await;
    let of_book = format!("{LINKS}?book={BOOK}");
    assert_eq!(world.get(ANN, &of_book).await["links"], json!([]));
    let made = world
        .ok(ANN, "POST", LINKS, &about("book", &typed("Tide", 2020, "tt0000001")))
        .await;
    let link = &made["links"][0];
    assert_eq!(
        (&link["about"], &link["relation"]),
        (&json!("book"), &json!("adaptation"))
    );
    assert_eq!(
        (&link["film"]["title"], &link["film"]["copies"]),
        (&json!("Tide"), &json!(0))
    );
    assert_eq!(
        link["film"]["identifiers"],
        json!([{"kind": "imdb", "value": "tt0000001"}])
    );
    let again = about("book", &typed("Tide", 2020, "tt0000001"));
    let refused = world.refused(ANN, "POST", LINKS, &again).await;
    assert_eq!(refused, (409, "screen_already_linked".to_owned()));

    let shown = world.get(BOB, &format!("me/books/{BOOK}/screen")).await;
    assert_eq!(
        (&shown["films"][0]["title"], &shown["films"][0]["trailer"]),
        (&json!("Tide"), &json!(false))
    );

    let one = format!("{LINKS}/{}?book={BOOK}", link["id"].as_str().unwrap());
    let changed = world.ok(ANN, "PUT", &one, &typed("Ebb", 2021, "tt0000002")).await;
    assert_eq!(changed["links"][0]["film"]["title"], "Ebb");
    assert_eq!(world.ok(ANN, "DELETE", &one, &Value::Null).await["links"], json!([]));
    let gone = world.refused(ANN, "DELETE", &one, &Value::Null).await;
    assert_eq!(gone, (404, "screen_link_not_found".to_owned()));
}

#[tokio::test]
async fn a_link_can_be_about_every_book_in_the_series() {
    let world = World::new().await;
    let made = world
        .ok(ANN, "POST", LINKS, &about("series", &typed("Tide", 2020, "tt0000001")))
        .await;
    assert_eq!(made["links"][0]["about"], "series");
    assert!(made["series"].is_string());
    let shown = world.get(BOB, &format!("me/books/{BOOK}/screen")).await;
    assert_eq!(shown["films"][0]["title"], "Tide");
}

#[tokio::test]
async fn only_an_admin_links_and_only_what_makes_sense() {
    let world = World::new().await;
    let good = about("book", &typed("Tide", 2020, "tt0000001"));
    for (verb, path) in [
        ("GET", format!("{LINKS}?book={BOOK}")),
        ("POST", LINKS.to_owned()),
        ("GET", "admin/screen/films".to_owned()),
        ("GET", "admin/video".to_owned()),
    ] {
        let body = if verb == "POST" { &good } else { &Value::Null };
        assert_eq!(world.send(BOB, verb, &path, body).await.0, 403, "{verb} {path}");
    }
    for film in [
        typed("Tide", 2020, "0000001"),
        typed("  ", 2020, "tt0000001"),
        typed("Tide", 12, "tt0000001"),
        json!({"relation": "adaptation"}),
        json!({"relation": "adaptation", "film": "x", "named": {"kind": "film", "title": "T", "identifiers": []}}),
    ] {
        let refused = world.refused(ANN, "POST", LINKS, &about("book", &film)).await;
        assert_eq!(refused, (400, "invalid_screen_request".to_owned()), "{film}");
    }
    let unknown = json!({"relation": "adaptation", "film": "nobody-has-it"});
    let refused = world.refused(ANN, "POST", LINKS, &about("book", &unknown)).await;
    assert_eq!(refused, (404, "screen_film_not_found".to_owned()));
    let elsewhere = json!({"book": "no-such-book", "about": "book", "film": typed("Tide", 2020, "tt0000001")});
    assert_eq!(world.send(ANN, "POST", LINKS, &elsewhere).await.0, 404);
}

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, header};
use serde_json::{Value, json};

use crate::api::ai::space::tests::world::{ANN, BOOK, ORIGIN, World, cookie_of};
use crate::api::assistant;

const QUAY: &str = "Corin Vale mended a net beside the wall while the tide went out over the stones.\n\n";
const GATE: &str = "Tamsin Orme oiled the gate before dawn, because the hinges had cried all winter.\n\n";
const NIGHT: &str = "Hester Pell read the letter twice and put it under the lamp, where nobody looked.\n\n";

fn harbour(chapters: &str) -> World {
    let world = World::new();
    let (first, second) = (format!("{QUAY}{}", GATE.repeat(16)), NIGHT.repeat(16));
    let length = |text: &str| i32::try_from(text.len()).unwrap();
    let ends = [length(&first), length(&second)];
    world.edition("harbour-1", BOOK, &[("first", first), ("second", second)]);
    world
        .db
        .execute_batch(&format!(
            "DELETE FROM reading_chapter WHERE edition_id='harbour-1';
             INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words)
             VALUES {chapters};"
        ))
        .unwrap();
    for (href, end) in ["first", "second"].into_iter().zip(ends) {
        world.read(ANN, "harbour-1", href, end);
    }
    world
}

fn named_only() -> World {
    harbour(
        "('harbour-1','first',0,9000,NULL,'The Quay',1,1,200),
         ('harbour-1','second',0,9000,NULL,'Salt & Rope',1,1,200)",
    )
}

fn with_an_interlude() -> World {
    harbour(&format!(
        "('harbour-1','first',0,{at},NULL,'Preface',1,1,20),
         ('harbour-1','first',{at},9000,1,'Chapter 1: The Oiled Gate',1,1,200),
         ('harbour-1','second',0,9000,NULL,'Interlude',1,1,200)",
        at = QUAY.len()
    ))
}

async fn told(world: &World, method: Method, path: &str, body: Option<Value>) -> Value {
    let request = Request::builder()
        .method(method.clone())
        .uri(format!("/api/v2/{path}"))
        .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(ANN)))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let local = path.split('?').next().unwrap();
    let reply = match super::super::route(&method, local) {
        Some(route) => Box::pin(super::super::serve(&world.api, request, route)).await,
        None => {
            Box::pin(assistant::serve(
                &world.api,
                request,
                assistant::route(&method, local).unwrap(),
            ))
            .await
        }
    };
    let reply = reply.unwrap();
    assert_eq!(reply.status(), 200, "{path}");
    let bytes = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
    let last = bytes.split(|byte| *byte == b'\n').rfind(|line| !line.is_empty());
    serde_json::from_slice(last.unwrap()).unwrap()
}

async fn recap(world: &World) -> Value {
    let asked = json!({"mode": "recap", "choice": "source", "depth": "deep"});
    told(world, Method::POST, &format!("books/{BOOK}/study"), Some(asked)).await
}

fn places(page: &Value) -> Vec<(&str, i64, Option<&str>)> {
    let sources = page["sources"].as_array().unwrap().iter();
    let mut places: Vec<_> = sources
        .map(|source| {
            (
                source["href"].as_str().unwrap(),
                source["chapter"].as_i64().unwrap(),
                source["chapterTitle"].as_str(),
            )
        })
        .collect();
    places.dedup();
    places
}

#[tokio::test]
async fn a_book_without_printed_numbers_says_so_and_names_its_chapters() {
    let world = named_only();
    let page = recap(&world).await;
    assert_eq!(page["numbered"], false, "{page}");
    assert_eq!(
        places(&page),
        [("first", 1, Some("The Quay")), ("second", 2, Some("Salt & Rope"))],
        "{page}"
    );
    let scopes = told(&world, Method::GET, &format!("books/{BOOK}/recap-scopes"), None).await;
    assert_eq!(scopes["numbered"], false, "{scopes}");
    let people = told(&world, Method::GET, &format!("books/{BOOK}/xray?scope=book"), None).await;
    assert_eq!(people["numbered"], false, "{people}");
}

#[tokio::test]
async fn a_part_without_a_number_is_named_beside_numbered_chapters() {
    let world = with_an_interlude();
    let page = recap(&world).await;
    assert_eq!(page.get("numbered"), None, "{page}");
    assert_eq!(
        places(&page),
        [
            ("first", 0, Some("Preface")),
            ("first", 1, None),
            ("second", 0, Some("Interlude"))
        ],
        "{page}"
    );
    let scopes = told(&world, Method::GET, &format!("books/{BOOK}/recap-scopes"), None).await;
    assert_eq!(scopes.get("numbered"), None, "{scopes}");
    assert_eq!(scopes["current"]["to"], 1, "{scopes}");
    assert_eq!(
        scopes["current"]["title"], "Chapter 1: The Oiled Gate",
        "not the name of the first file: {scopes}"
    );
}

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, header};
use serde_json::Value;

use crate::api::ai::space::tests::world::{ANN, BOOK, World, cookie_of};

const MORNING: &str =
    "That morning they met Corin Vale. Corin Vale laughed. Corin Vale mended a net beside the wall.\n\n";
const NOON: &str = "At noon they met Tamsin Orme. Tamsin Orme laughed. Tamsin Orme called across the square.\n\n";
const EVENING: &str = "By evening they met Hester Pell. Hester Pell laughed. Hester Pell asked about the letter.\n\n";
const NIGHT: &str = "That night they met Jory Reed. Jory Reed laughed. Jory Reed asked about the door.\n\n";

fn quiet() -> String {
    "nothing else stirred along the water and the boats lay still.\n\n".repeat(20)
}

fn crossing() -> World {
    let world = World::new();
    world.edition(
        "crossing-1",
        BOOK,
        &[
            ("first", format!("{MORNING}{NOON}{}", quiet())),
            ("second", format!("{EVENING}{NIGHT}{}", quiet())),
        ],
    );
    for (href, length) in [
        ("first", MORNING.len() + NOON.len() + quiet().len()),
        ("second", EVENING.len() + NIGHT.len() + quiet().len()),
    ] {
        world.read(ANN, "crossing-1", href, i32::try_from(length).unwrap());
    }
    world
}

fn print(world: &World) {
    let (noon, first) = (MORNING.len(), MORNING.len() + NOON.len() + quiet().len());
    let (night, second) = (EVENING.len(), EVENING.len() + NIGHT.len() + quiet().len());
    world
        .db
        .execute_batch(&format!(
            "DELETE FROM reading_chapter WHERE edition_id='crossing-1';
             INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words)
             VALUES('crossing-1','first',0,{noon},5,'Chapter 5',1,1,12),
                   ('crossing-1','first',{noon},{first},6,'Chapter 6',1,1,12),
                   ('crossing-1','second',0,{night},6,'Chapter 6',0,1,12),
                   ('crossing-1','second',{night},{second},7,'Chapter 7',1,1,12);"
        ))
        .unwrap();
}

async fn debrief(world: &World, query: &str) -> Value {
    let path = format!("books/{BOOK}/debrief");
    let request = Request::builder()
        .uri(format!("/api/v2/{path}?{query}"))
        .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(ANN)))
        .body(Body::empty())
        .unwrap();
    let route = super::route(&Method::GET, &path).unwrap();
    let reply = Box::pin(super::serve(&world.api, request, route)).await.unwrap();
    assert_eq!(reply.status(), 200, "{query}");
    serde_json::from_slice(&to_bytes(reply.into_body(), 65_536).await.unwrap()).unwrap()
}

fn quotes(told: &Value) -> Vec<&str> {
    let moments = told["moments"].as_array().unwrap();
    moments.iter().map(|one| one["quote"].as_str().unwrap()).collect()
}

fn from(told: &Value, lines: &[&str]) -> Vec<bool> {
    let quotes = quotes(told);
    let told_in = |line: &&str| quotes.iter().any(|quote| line.contains(quote));
    lines.iter().map(told_in).collect()
}

#[tokio::test]
async fn looking_back_tells_the_printed_chapter_across_files() {
    let world = crossing();
    print(&world);
    let noon = MORNING.len() + 4;
    for place in [format!("href=first&at={noon}"), "href=second&at=3".to_owned()] {
        let told = debrief(&world, &format!("chapter=1&{place}")).await;
        assert_eq!(told["chapter"], 6, "{told}");
        assert_eq!(told["met"], serde_json::json!(["Tamsin Orme", "Hester Pell"]), "{told}");
        assert_eq!(from(&told, &[NOON, EVENING]), [true, true], "{told}");
        assert_eq!(from(&told, &[MORNING, NIGHT]), [false, false], "{told}");
    }
    let last = debrief(&world, &format!("chapter=2&href=second&at={}", EVENING.len())).await;
    assert_eq!(last["chapter"], 7, "{last}");
    assert_eq!(from(&last, &[EVENING, NIGHT]), [false, true], "{last}");
}

#[tokio::test]
async fn an_older_app_and_a_book_without_printed_chapters_keep_the_files() {
    let world = crossing();
    let expected = [vec![MORNING, NOON], vec![EVENING, NIGHT]];
    for printed in [false, true] {
        if printed {
            print(&world);
        }
        for (chapter, lines) in (1..).zip(&expected) {
            let told = debrief(&world, &format!("chapter={chapter}")).await;
            assert_eq!(told["chapter"], chapter, "{told}");
            let quotes = quotes(&told);
            assert!(!quotes.is_empty(), "{told}");
            assert!(
                quotes.iter().all(|quote| lines.iter().any(|line| line.contains(quote))),
                "{told}"
            );
        }
    }
    let beyond = debrief(&world, "chapter=9").await;
    assert!(quotes(&beyond).is_empty(), "{beyond}");
}

#[tokio::test]
async fn a_place_in_a_book_with_a_chapter_to_each_file_tells_that_file() {
    let world = crossing();
    let told = debrief(&world, "chapter=2&href=second&at=9").await;
    assert_eq!(told, debrief(&world, "chapter=2").await);
}

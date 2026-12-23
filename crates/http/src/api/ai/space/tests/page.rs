use std::time::{Duration, Instant};

use rusqlite::params;
use serde_json::{Value, json};
use wordperch_library_api::notebook::Notebook as _;

use super::script::{keep, say};
use super::world::{ANN, BOB, BOOK, World};
use crate::{Services, Tested};

const SOON: Duration = Duration::from_millis(400);

fn note(world: &World, id: &str, (href, at): (&str, i64), body: &str, updated: i64) {
    world
        .db
        .execute(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,
                created_at,updated_at) VALUES(?,?,?,'e1',?,?,?,'the lantern swung',?,1,1,?)",
            params![id, ANN, BOOK, href, at, at + 17, body, updated],
        )
        .unwrap();
}

fn card(world: &World, note: &str, due: i64) {
    world
        .db
        .execute(
            "INSERT INTO ai_card_review(principal_id,note_id,note_revision,due_at) VALUES(?,?,1,?)",
            params![ANN, note, due],
        )
        .unwrap();
}

#[tokio::test]
async fn one_read_brings_everything_around_a_book() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    let empty = world.space(ANN).await;
    assert_eq!(
        (&empty["book"], &empty["ai"], &empty["chats"]),
        (&json!(BOOK), &json!(true), &json!([]))
    );
    assert_eq!(
        (&empty["hasRecap"], &empty["hasQuiz"], &empty["cardsDue"]),
        (&json!(false), &json!(false), &json!(0))
    );
    let thread = world.chat(ANN).await;
    let steps = vec![keep("Likes the stone road best."), say(&["It is old."])];
    world.ask(ANN, &thread, "How old is the road?", steps).await;
    for (id, at, body, updated) in [
        ("n1", 10, "First", 1),
        ("n2", 20, "Second", 2),
        ("n3", 30, "Third", 3),
        ("n4", 40, "So far #recap", 4),
        ("h1", 50, "", 5),
    ] {
        note(&world, id, ("one", at), body, updated);
    }
    note(&world, "late", ("three", 10), "Corvane has it", 9);
    card(&world, "n1", 1);
    card(&world, "n2", 9_999_999_999);
    card(&world, "late", 1);
    let review: String = world
        .db
        .query_row("SELECT id FROM ai_card_review WHERE note_id='n1'", [], |r| r.get(0))
        .unwrap();
    let graded = |reader| <Tested as Services>::LibraryNotebook::book_of_review(&world.db, reader, &review).unwrap();
    assert_eq!(
        (graded(ANN).as_deref(), graded(BOB)),
        (Some(BOOK), None),
        "whose page a grade refreshes"
    );
    let page = world.space(ANN).await;
    assert_eq!(
        (&page["chatCount"], &page["chats"][0]["title"]),
        (&json!(1), &json!("How old is the road?"))
    );
    assert!(
        page["chats"][0]["preview"].as_str().unwrap().contains("It is old."),
        "{page}"
    );
    assert_eq!(page["known"][0]["text"], "Likes the stone road best.");
    assert_eq!(
        (&page["notes"]["count"], &page["highlights"]["count"]),
        (&json!(4), &json!(1))
    );
    let newest = page["notes"]["newest"].as_array().unwrap().iter();
    let newest: Vec<&Value> = newest.map(|note| &note["id"]).collect();
    assert_eq!(newest, ["n4", "n3", "n2"]);
    assert_eq!(page["notes"]["newest"][0]["chapter"], 1);
    assert_eq!(
        (&page["cardsDue"], &page["hasRecap"]),
        (&json!(1), &json!(true)),
        "only what is due and reached"
    );
    assert!(!page.to_string().contains("Corvane"), "{page}");
}

#[tokio::test]
async fn two_hundred_chats_and_a_hundred_items_are_one_quick_read() {
    let world = World::new();
    world.read(ANN, "e1", "one", 1_000);
    world.many_chats(ANN, 200);
    world.many_items(ANN, 100);
    let first = Instant::now();
    let page = world.space(ANN).await;
    let first = first.elapsed();
    assert_eq!(
        (&page["chatCount"], page["chats"].as_array().unwrap().len()),
        (&json!(200), 50)
    );
    assert_eq!(page["known"].as_array().unwrap().len(), 100);
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        world.space(ANN).await;
        times.push(start.elapsed());
    }
    times.sort();
    let size = page.to_string().len();
    println!(
        "the page: first {first:?}, then {:?} at the middle and {:?} at most, {size} bytes",
        times[10], times[19]
    );
    assert!(times[10] < SOON, "{:?}", times[10]);
    let start = Instant::now();
    let list = world.get(ANN, "me/ai/threads?q=lantern").await;
    println!("a search: {:?}", start.elapsed());
    assert_eq!(list["threads"].as_array().unwrap().len(), 200);
}

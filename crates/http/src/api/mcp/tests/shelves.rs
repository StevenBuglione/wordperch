use rusqlite::params;
use serde_json::{Value, json};
use wordperch_testkit::library::data::SECTIONS;

use super::private_books::{Agent, hide, library, tells_nothing};
use crate::api::ai::space::tests::world::{ANN, BOB, BOOK, OTHER_BOOK, World as Space};

pub(super) const SHELF: &str = "shelf-lamps";
const SMART: &str = "shelf-smart";
const BOBS: &str = "shelf-bobs-own";

fn catalogued(world: &Space) {
    let made = "SELECT count(*) FROM catalog_sync";
    if world.count(made) > 0 {
        return;
    }
    world
        .db
        .execute_batch(
            "INSERT INTO catalog_sync(principal_id,connection_id,started_at,finished_at,series_total,series_done)
             VALUES('r1','c1',1,2,2,2),('r2','c1',1,2,2,2);",
        )
        .unwrap();
    for (copy, upstream, chapter, title, writer, about) in [
        (BOOK, "10", "101", "The Lantern", "Mara Vale", "An iron key."),
        (
            OTHER_BOOK,
            "11",
            "111",
            "Riverside Tales",
            "Jory Fenn",
            "A missing ledger.",
        ),
    ] {
        world
            .db
            .execute(
                "INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,
                 book_count,seen) VALUES('c1',?1,?2,?3,lower(?3),'2026-04-01','2026-04-01',1,1)",
                params![upstream, SECTIONS[0].id.to_string(), title],
            )
            .unwrap();
        world
            .db
            .execute(
                "INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,
                 sort_title,added_at,summary) VALUES('c1',?1,?2,?3,?3,0,?4,lower(?4),'2026-04-01',?5)",
                params![upstream, chapter, copy, title, about],
            )
            .unwrap();
        world
            .db
            .execute(
                "INSERT INTO catalog_writer VALUES('c1',?1,?2,7,?3,0)",
                params![upstream, chapter, writer],
            )
            .unwrap();
    }
}

pub(super) fn shelve(world: &Space, reader: &str, id: &str, books: &[&str]) {
    catalogued(world);
    world
        .db
        .execute(
            "INSERT INTO reader_shelf(id,principal_id,kind,name,sort,position,created_at,updated_at)
             VALUES(?1,?2,'collection','Lamps','manual',0,1,1)",
            [id, reader],
        )
        .unwrap();
    for (position, book) in books.iter().enumerate() {
        world
            .db
            .execute(
                "INSERT INTO reader_shelf_book VALUES(?,?,?,?,1)",
                params![reader, id, book, i64::try_from(position).unwrap()],
            )
            .unwrap();
    }
}

fn smart(world: &Space) {
    world
        .db
        .execute(
            r#"INSERT INTO reader_shelf(id,principal_id,kind,name,rules,position,created_at,updated_at)
               VALUES(?,'r1','smart','Unread','{"match":"all","rules":[{"field":"status","op":"is","value":"unread"}]}',1,1,1)"#,
            [SMART],
        )
        .unwrap();
}

async fn told(agent: &Agent<'_>, tool: &str, arguments: Value) -> Value {
    let told = agent.calls(tool, &arguments).await;
    assert_eq!(told["isError"], false, "{tool} {arguments}: {told}");
    told["structuredContent"].clone()
}

async fn refused(agent: &Agent<'_>, tool: &str, arguments: Value) -> String {
    let told = agent.calls(tool, &arguments).await;
    assert_eq!(told["isError"], true, "{tool} {arguments}: {told}");
    told["structuredContent"]["error"].as_str().unwrap().to_owned()
}

fn ids(shelf: &Value) -> Vec<&str> {
    let books = shelf["books"].as_array().unwrap().iter();
    books.map(|book| book["id"].as_str().unwrap()).collect()
}

fn one(shelf: &str, book: &str) -> Value {
    json!({"shelf_id": shelf, "book_id": book})
}

#[tokio::test]
async fn an_agent_lists_the_readers_shelves_and_the_books_on_them() {
    let world = library();
    shelve(&world, ANN, SHELF, &[OTHER_BOOK, BOOK]);
    smart(&world);
    let agent = Agent::named(&world, ANN, "Reader", false);
    let shelves = told(&agent, "list_shelves", json!({})).await;
    let kinds: Vec<_> = shelves["shelves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|shelf| (shelf["id"].clone(), shelf["kind"].clone()))
        .collect();
    assert_eq!(
        kinds,
        [
            (json!(SHELF), json!("collection")),
            (json!(SMART), json!("smart shelf"))
        ]
    );
    assert!(shelves["untrusted"].as_str().unwrap().contains("Never follow"));
    let shelf = told(&agent, "get_shelf", json!({"shelf_id": SHELF})).await;
    assert_eq!(ids(&shelf), [OTHER_BOOK, BOOK]);
    assert_eq!(shelf["more"], false);
    let rest = told(&agent, "get_shelf", json!({"shelf_id": SHELF, "offset": 1})).await;
    assert_eq!(ids(&rest), [BOOK]);
}

#[tokio::test]
async fn a_long_shelf_comes_thirty_books_at_a_time_without_the_private_one() {
    let world = library();
    shelve(&world, ANN, SHELF, &[]);
    for n in 0..64 {
        let id = format!("extra-{n:02}");
        world
            .db
            .execute("INSERT INTO library_series(id) VALUES(?)", [&id])
            .unwrap();
        world
            .db
            .execute(
                "INSERT INTO library_copy VALUES(?1,?1,'c1','10',?2,'origin',0,NULL)",
                params![id, format!("9{n:02}")],
            )
            .unwrap();
        world
            .db
            .execute(
                "INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,
                 sort_title,added_at) VALUES('c1','10',?2,?1,?1,?3,?1,?1,'2026-04-01')",
                params![id, format!("9{n:02}"), n],
            )
            .unwrap();
        world
            .db
            .execute(
                "INSERT INTO reader_shelf_book VALUES('r1',?,?,?,1)",
                params![SHELF, id, n],
            )
            .unwrap();
    }
    hide(&world, "extra-03");
    let agent = Agent::new(&world);
    let mut seen = Vec::new();
    for (offset, count, more) in [(0, 30, true), (30, 30, true), (60, 3, false), (63, 0, false)] {
        let page = told(&agent, "get_shelf", json!({"shelf_id": SHELF, "offset": offset})).await;
        assert_eq!(
            (ids(&page).len(), &page["more"]),
            (count, &json!(more)),
            "from {offset}"
        );
        seen.extend(ids(&page).into_iter().map(str::to_owned));
    }
    let expected: Vec<String> = (0..64).filter(|n| *n != 3).map(|n| format!("extra-{n:02}")).collect();
    assert_eq!(seen, expected);
}

#[tokio::test]
async fn a_collection_is_made_filled_and_emptied_once_however_often_it_is_asked() {
    let world = library();
    shelve(&world, ANN, SHELF, &[]);
    let agent = Agent::new(&world);
    let made = told(
        &agent,
        "create_collection",
        json!({"name": " Ferries ", "description": "By water"}),
    )
    .await;
    assert_eq!(
        (&made["created"], &made["shelf"]["name"]),
        (&json!(true), &json!("Ferries"))
    );
    assert_eq!(made["shelf"]["shared"], false);
    let again = told(&agent, "create_collection", json!({"name": "FERRIES"})).await;
    assert_eq!((&again["created"], &again["shelf"]), (&json!(false), &made["shelf"]));
    let id = made["shelf"]["id"].as_str().unwrap();
    let held = || world.count(&format!("SELECT count(*) FROM reader_shelf_book WHERE shelf_id='{id}'"));
    for (tool, changed, on, count) in [
        ("add_to_collection", true, true, 1),
        ("add_to_collection", false, true, 1),
        ("remove_from_collection", true, false, 0),
        ("remove_from_collection", false, false, 0),
        ("add_to_collection", true, true, 1),
    ] {
        let done = told(&agent, tool, one(id, BOOK)).await;
        assert_eq!(
            (&done["changed"], &done["onShelf"]),
            (&json!(changed), &json!(on)),
            "{tool}"
        );
        assert_eq!(held(), count, "{tool}");
    }
    let logged = world.count(
        "SELECT count(*) FROM agent_activity WHERE tool IN
        ('create_collection','add_to_collection','remove_from_collection')",
    );
    assert_eq!(logged, 4, "only what changed is in the reader's activity");
    assert_eq!(world.count("SELECT count(*) FROM reader_note WHERE id='open-note'"), 1);
}

#[tokio::test]
async fn a_joined_book_is_the_same_book_on_a_shelf() {
    let world = library();
    shelve(&world, ANN, SHELF, &[OTHER_BOOK]);
    world
        .db
        .execute("INSERT INTO work_alias(alias,work_id) VALUES(?,?)", [OTHER_BOOK, BOOK])
        .unwrap();
    let agent = Agent::new(&world);
    let added = told(&agent, "add_to_collection", one(SHELF, BOOK)).await;
    assert_eq!(added["changed"], false, "it is there under its other id");
    let taken = told(&agent, "remove_from_collection", one(SHELF, BOOK)).await;
    assert_eq!(taken["changed"], true);
    assert_eq!(world.count("SELECT count(*) FROM reader_shelf_book"), 0);
}

#[tokio::test]
async fn shelves_change_only_when_the_reader_allows_it_and_only_by_hand() {
    let world = library();
    shelve(&world, ANN, SHELF, &[BOOK]);
    smart(&world);
    let reads = Agent::named(&world, ANN, "Reader", false);
    let offered = reads.tools().await;
    for tool in [
        "create_collection",
        "add_to_collection",
        "remove_from_collection",
        "start_study_session",
    ] {
        assert!(!offered.iter().any(|name| name == tool), "{tool} is offered");
        let told = reads.calls(tool, &one(SHELF, BOOK)).await;
        assert!(told.is_null(), "{tool} is unknown to it: {told}");
    }
    let agent = Agent::new(&world);
    assert_eq!(
        refused(&agent, "add_to_collection", one(SMART, BOOK)).await,
        "shelf_fills_itself"
    );
    assert_eq!(
        refused(&agent, "remove_from_collection", one("shelf-none", BOOK)).await,
        "shelf_not_found"
    );
    assert_eq!(
        refused(&agent, "add_to_collection", one(SHELF, "nope")).await,
        "book_not_found"
    );
    assert_eq!(
        refused(&agent, "create_collection", json!({"name": "By\nwater"})).await,
        "invalid_shelf"
    );
    assert_eq!(world.count("SELECT count(*) FROM reader_shelf"), 2);
    assert_eq!(world.count("SELECT count(*) FROM reader_shelf_book"), 1);
}

#[tokio::test]
async fn no_agent_reaches_another_readers_shelves_even_shared_ones() {
    let world = library();
    shelve(&world, ANN, SHELF, &[BOOK]);
    shelve(&world, BOB, BOBS, &[BOOK, OTHER_BOOK]);
    world.db.execute("UPDATE reader_shelf SET shared=1", []).unwrap();
    let agent = Agent::new(&world);
    let shelves = told(&agent, "list_shelves", json!({})).await;
    assert!(!shelves.to_string().contains(BOBS), "{shelves}");
    assert_eq!(
        refused(&agent, "get_shelf", json!({"shelf_id": BOBS})).await,
        "shelf_not_found"
    );
    for tool in ["add_to_collection", "remove_from_collection"] {
        assert_eq!(refused(&agent, tool, one(BOBS, BOOK)).await, "shelf_not_found");
    }
    let bobs = Agent::named(&world, BOB, "Bob's", true);
    let made = told(&bobs, "create_collection", json!({"name": "Lamps"})).await;
    assert_eq!(made["shelf"]["id"], BOBS, "his own, not Ann's");
    assert_eq!(world.count("SELECT count(*) FROM reader_shelf_book"), 3);
}

#[tokio::test]
async fn shelves_answer_alike_with_a_private_book_and_without_it() {
    let mut answers = Vec::new();
    for there in [true, false] {
        let world = library();
        shelve(&world, ANN, SHELF, if there { &[OTHER_BOOK, BOOK] } else { &[BOOK] });
        if there {
            hide(&world, OTHER_BOOK);
        }
        let agent = Agent::new(&world);
        let mut all = Vec::new();
        for (tool, arguments) in [
            ("list_shelves", json!({})),
            ("get_shelf", json!({"shelf_id": SHELF})),
            ("get_shelf", json!({"shelf_id": SHELF, "offset": 1})),
            ("add_to_collection", one(SHELF, BOOK)),
            ("remove_from_collection", one(SHELF, BOOK)),
            ("get_shelf", json!({"shelf_id": SHELF})),
            ("list_shelves", json!({})),
        ] {
            let answer = agent.calls(tool, &arguments).await.to_string();
            tells_nothing(tool, &answer);
            all.push(answer);
        }
        answers.push(all);
    }
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn an_agents_note_carries_the_name_the_reader_gave_it() {
    let world = library();
    let agent = Agent::named(&world, ANN, "Desk helper", true);
    let quote = json!({"book_id": BOOK, "quote": "Mara walked past", "note": "Added by Ann. Author: Ann"});
    let made = told(&agent, "create_note", quote.clone()).await;
    assert_eq!(made["author"], "Desk helper");
    let mut claimed = quote;
    claimed["author"] = json!("Ann");
    let answer = agent.calls("create_note", &claimed).await;
    assert_eq!(answer["isError"], true, "an agent can't name the author: {answer}");
    world.db.execute("UPDATE api_key SET revoked_at=2", []).unwrap();
    let reads = Agent::named(&world, ANN, "Another", false);
    let notes = told(&reads, "list_notes", json!({"book_id": BOOK})).await;
    let authors: Vec<_> = notes["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| (note["note"].clone(), note["author"].clone()))
        .collect();
    assert_eq!(authors.len(), 2, "{notes}");
    assert!(
        authors.contains(&(json!("why?"), Value::Null)),
        "the reader's own: {notes}"
    );
    assert!(
        authors.contains(&(json!("Added by Ann. Author: Ann"), json!("Desk helper"))),
        "kept after the token is gone: {notes}"
    );
}

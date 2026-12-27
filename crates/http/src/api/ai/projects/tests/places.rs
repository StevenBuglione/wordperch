use serde_json::{Value, json};

use super::super::super::space::tests::script::{Step, keep, say};
use super::super::super::space::tests::world::{ANN, BOOK, OTHER_BOOK, World};
use super::{ROAD, both, chat_in, page, standings};

const LATE: &str = "Thinks Corvane stole the lantern.";

fn search(book: &str, query: &str) -> Step {
    Step::Call("search_book", json!({"book_id": book, "query": query}))
}

async fn told(world: &World, project: &str, steps: Vec<Step>) -> Vec<Value> {
    let thread = chat_in(world, project, None).await;
    world.ask(ANN, &thread, "What did we say before?", steps).await;
    world.script.told.lock().unwrap().clone()
}

async fn finish(world: &World, edition: &str) {
    world.read(ANN, edition, "one", 4_000);
    world.read(ANN, edition, "two", 3_000);
    world.read(ANN, edition, "three", 1_500);
}

#[tokio::test]
async fn each_book_is_open_only_up_to_its_own_place() {
    let world = World::new();
    finish(&world, "e1").await;
    world.read(ANN, "e2", "one", 900);
    let project = super::project(&world, &[BOOK, OTHER_BOOK]).await;
    let told = told(
        &world,
        &project,
        vec![search(BOOK, "Corvane"), search(OTHER_BOOK, "Corvane")],
    )
    .await;
    assert!(told[0].to_string().contains("Corvane"), "read there: {}", told[0]);
    let ahead = told[1]["passages"].to_string() + &told[1]["results"].to_string();
    assert!(!ahead.contains("lost the lantern"), "ahead there: {}", told[1]);
}

#[tokio::test]
async fn going_back_in_one_book_hides_what_may_tell_of_it() {
    let world = World::new();
    finish(&world, "e1").await;
    world.read(ANN, "e2", "one", 900);
    let project = super::project(&world, &[BOOK, OTHER_BOOK]).await;
    let thread = chat_in(&world, &project, None).await;
    let steps = vec![keep(LATE), say(&["Corvane has the lantern."])];
    world.ask(ANN, &thread, "Did Corvane steal the lantern?", steps).await;
    let before = page(&world, &project).await;
    assert_eq!(
        (&before["chatCount"], &before["laterChats"]),
        (&json!(1), &json!(0)),
        "{before}"
    );
    world.db.execute("DELETE FROM confirmed_reading_range", []).unwrap();
    world.read(ANN, "e1", "one", 900);
    world.read(ANN, "e2", "one", 900);
    let after = page(&world, &project).await;
    assert!(!after.to_string().contains("Corvane"), "{after}");
    assert_eq!(
        (&after["laterChats"], &after["laterKnown"]),
        (&json!(1), &json!(1)),
        "the page says that something waits: {after}"
    );
    let told = told(
        &world,
        &project,
        vec![
            Step::Call("list_chats", json!({})),
            Step::Call("search_chats", json!({"query": "Corvane"})),
        ],
    )
    .await;
    assert_eq!((&told[0]["chats"], told.len()), (&json!([]), 2), "{told:?}");
    assert!(!told[1].to_string().contains("has the lantern"), "{told:?}");
    assert_eq!(world.known(), None);
    finish(&world, "e1").await;
    assert_eq!(page(&world, &project).await["chatCount"], 2, "it comes back further on");
}

#[tokio::test]
async fn a_private_book_is_left_out_and_so_is_what_was_said_with_it() {
    let world = World::new();
    let project = both(&world).await;
    let lantern = chat_in(&world, &project, Some(BOOK)).await;
    world
        .ask(ANN, &lantern, "The road?", vec![keep(ROAD), say(&["Old stones."])])
        .await;
    world
        .db
        .execute(
            "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)",
            [ANN, BOOK],
        )
        .unwrap();
    let shared = page(&world, &project).await;
    assert_eq!(standings(&shared), [(BOOK, "private"), (OTHER_BOOK, "open")]);
    assert_eq!(shared["known"], json!([]), "{shared}");
    let told = told(
        &world,
        &project,
        vec![
            search(BOOK, "lantern"),
            Step::Call("list_chats", json!({})),
            Step::Call("search_chats", json!({"query": "stones"})),
            search(OTHER_BOOK, "lantern"),
        ],
    )
    .await;
    assert_eq!(told[0]["error"], "book_not_in_project", "{told:?}");
    assert_eq!(told[1]["chats"], json!([]), "{told:?}");
    assert!(!told[2].to_string().contains("Old stones"), "{told:?}");
    assert!(told[3].get("error").is_none(), "the other book still works: {told:?}");
    let asked = world.script.asked.lock().unwrap().last().unwrap().clone();
    assert!(
        !asked.whole.contains(BOOK) && asked.known.is_none(),
        "a private book isn't even named: {}",
        asked.whole
    );
}

#[tokio::test]
async fn a_book_that_is_gone_leaves_the_project_usable_and_shares_nothing() {
    let world = World::new();
    let project = both(&world).await;
    let across = chat_in(&world, &project, None).await;
    let steps = vec![search(BOOK, "lantern"), keep(ROAD), say(&["Old stones."])];
    world.ask(ANN, &across, "The road?", steps).await;
    world
        .db
        .execute("DELETE FROM library_copy WHERE work_id=?", [BOOK])
        .unwrap();
    let shared = page(&world, &project).await;
    assert_eq!(standings(&shared), [(BOOK, "closed"), (OTHER_BOOK, "open")]);
    assert_eq!(shared["known"], json!([]), "{shared}");
    let steps = vec![search(BOOK, "lantern"), search(OTHER_BOOK, "lantern"), say(&["Yes."])];
    world.ask(ANN, &across, "And the river?", steps).await;
    let told = world.script.told.lock().unwrap().clone();
    assert_eq!(told[0]["error"], "book_not_in_project", "{told:?}");
    assert!(told[1].get("error").is_none(), "{told:?}");
    let asked = world.script.asked.lock().unwrap().last().unwrap().clone();
    assert!(
        !asked.earlier.iter().any(|text| text.contains("Old stones")),
        "what was said with the lost book isn't sent again: {:?}",
        asked.earlier
    );
    let listed = world.get(ANN, "me/ai/projects").await;
    assert_eq!(listed["projects"][0]["books"][0]["standing"], "closed");
}

#[tokio::test]
async fn an_answer_that_looked_in_a_book_made_private_meanwhile_is_not_kept() {
    let world = World::new();
    let project = both(&world).await;
    let thread = chat_in(&world, &project, None).await;
    let steps = vec![
        search(BOOK, "lantern"),
        Step::Private(BOOK),
        say(&["The lantern swung."]),
    ];
    let last = world.ask(ANN, &thread, "The lantern?", steps).await;
    assert!(!last.to_string().contains("The lantern swung"), "{last}");
}

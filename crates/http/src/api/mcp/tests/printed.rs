use serde_json::{Value, json};

use super::private_books::{Agent, library};
use crate::api::ai::space::tests::world::{ANN, BOOK};

async fn told(agent: &Agent<'_>, tool: &'static str) -> Value {
    let told = agent.calls(tool, &json!({"book_id": BOOK})).await;
    assert_eq!(told["isError"], false, "{tool}: {told}");
    serde_json::from_str(told["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[tokio::test]
async fn an_agent_hears_the_chapter_the_book_prints() {
    let world = library();
    world.open_at(ANN, "e1", "one", 950);
    world
        .db
        .execute_batch(
            "DELETE FROM reading_chapter WHERE edition_id='e1';
             INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words)
             VALUES('e1','one',0,400,5,'Chapter 5',1,1,60), ('e1','one',400,900,6,'Chapter 6',1,1,80),
                   ('e1','one',900,9000,7,'Chapter 7',1,1,900);",
        )
        .unwrap();
    let agent = Agent::new(&world);
    let place = told(&agent, "get_reading_position").await;
    assert_eq!(
        (&place["chapter"], &place["chapters"]),
        (&json!(7), &json!(3)),
        "{place}"
    );
    assert_eq!(place["readThroughChapter"], 6, "{place}");
    let book = told(&agent, "get_book").await;
    assert_eq!(book["sections"][0]["chapter"], 6, "{book}");
}

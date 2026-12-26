use std::time::Duration;

use serde_json::{Value, json};
use wordperch_testkit::library::data::OWNER;

use super::Shelves;
use crate::api::browse::tests::linked::{bind, connect, sync};

#[tokio::test]
async fn home_says_the_words_left_in_the_chapter_and_in_the_book() {
    let (home, _north) = Shelves::reaching(connect);
    let ada = home.enroll("ada").await;
    bind(&home.house, &home.id("ada"), &OWNER);
    sync(&home.house, &[&ada]).await;
    let books = home.books(&ada).await;
    let book = &books.iter().find(|(title, _)| title == "Old Ledger").unwrap().1;
    let path = format!("books/{book}/prepare");
    let mut opened = home.house.call("POST", &path, &ada, json!({})).await;
    while opened.status == 202 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        opened = home.house.call("POST", &path, &ada, json!({})).await;
    }
    assert_eq!(opened.status, 200, "{}", opened.body);
    let edition = opened.body["editionId"].as_str().unwrap();
    let half: i64 = home
        .house
        .db
        .query_row(
            "SELECT length(text)/2 FROM reading_resource WHERE edition_id=? AND href='one.xhtml'",
            [edition],
            |row| row.get(0),
        )
        .unwrap();
    let read_to = |href: &str, offset: i64| {
        home.change(
            "INSERT OR REPLACE INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES(?,?,?,?,1,1)",
            rusqlite::params![home.id("ada"), edition, href, offset],
        );
    };
    let left = async || {
        let shown = home.house.call("GET", "home", &ada, Value::Null).await.body["featured"].take();
        assert_eq!(shown["id"], json!(book));
        ["words", "wordsLeft", "chapterWordsLeft"].map(|name| shown[name].as_i64().unwrap())
    };

    read_to("one.xhtml", half);
    let [words, in_the_book, in_the_chapter] = left().await;
    let chapter = words / 2;
    assert!(
        (in_the_chapter - chapter / 2).abs() < 20,
        "{in_the_chapter} of {chapter}"
    );
    assert_eq!(in_the_book, chapter + in_the_chapter);
    read_to("two.xhtml", 0);
    assert_eq!(left().await, [words, chapter, chapter]);
}

use serde_json::json;

use crate::actions::{Session, library, reading};
use crate::world::run;

pub(crate) const NAMED: &str =
    "UPDATE reading_resource SET text = REPLACE(REPLACE(REPLACE(text, 'Chapter One', 'Low Waters.'),
           'Chapter Two', 'A Far Ferry'), 'Chapter Three', 'The Drownings') || char(10) || hex(zeroblob(4000))
         WHERE href LIKE 'c%'";

pub(crate) const ONLY_NAMED: &str =
    "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words) VALUES
           ('e1', 'c1.xhtml', 0, 32, NULL, 'Low Waters', 1, 1, 0),
           ('e1', 'c2.xhtml', 0, 56, NULL, 'A Far Ferry', 1, 1, 0),
           ('e1', 'c3.xhtml', 0, 27, NULL, 'The Drownings', 1, 1, 0)";

#[tokio::test]
async fn a_chapters_number_moves_nothing_where_the_chapters_have_only_names() {
    let world = library().await;
    run(&world.store, NAMED);
    run(&world.store, ONLY_NAMED);
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    for words in ["Go to chapter one.", "Go to chapter 2.", "Go to the third chapter."] {
        let unclear = talk.asks(words, "chapter").await;
        assert_eq!(unclear, json!({"type": "unclear", "reason": "only_named"}), "{words}");
    }
    let next = talk.asks("Go to the previous chapter.", "chapter").await;
    assert_eq!(next["place"], json!({"href": "c1.xhtml", "offset": 0}));
}

#[tokio::test]
async fn a_book_without_any_contents_opens_the_chapter_its_screens_call_by_that_number() {
    let world = library().await;
    run(&world.store, NAMED);
    let mut talk = Session::open(&world, "ann", reading(14)).await;
    for (words, href) in [("Go to chapter two.", "c2.xhtml"), ("Go to chapter one.", "c1.xhtml")] {
        let action = talk.asks(words, "chapter").await;
        assert_eq!(action["place"], json!({"href": href, "offset": 0}), "{words}");
        talk.performs(&action, false).await;
    }
    let missing = talk.asks("Go to chapter nine.", "chapter").await;
    assert_eq!(missing, json!({"type": "unclear", "reason": "chapter"}));
}

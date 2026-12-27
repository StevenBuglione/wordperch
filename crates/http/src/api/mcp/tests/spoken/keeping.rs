use rusqlite::params;
use wordperch_contract::types::{BookJournal, NotePage};

use super::*;
use crate::api::ai::space::tests::script::Step;
use crate::api::ai::space::tests::world::{ANN, BOOK, World as Space};
use crate::api::note_pages::tests::desk;
use crate::api::tidying::round;

const HOUR: i64 = 60 * 60;
const REMARK: &str = "I think Mara is walking away from somebody.";
const QUESTION: &str = "Why does the lantern swing?";
const BY_HAND: &str = "SELECT count(*) FROM notebook_change WHERE origin<>'tidy'";

fn marked(db: &rusqlite::Connection, id: &str, href: &str, quote: &str, at: i64) {
    let end = 8 + i64::try_from(quote.len()).unwrap();
    db.execute(
        "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
         VALUES(?1,?2,?3,'e1',?4,8,?5,?6,'',1,?7,?7)",
        params![id, ANN, BOOK, href, end, quote, at],
    )
    .unwrap();
}

fn stopped_reading(db: &rusqlite::Connection, at: i64) {
    let stopped = "UPDATE reading_checkpoint SET saved_at=? WHERE principal_id=?";
    db.execute(stopped, params![at, ANN]).unwrap();
}

fn from(scraps: &[&str], note: Value) -> Value {
    let mut note = note;
    note["scraps"] = json!(scraps);
    for (field, empty) in [("page", ""), ("replaces", ""), ("quote", "")] {
        note[field] = json!(empty);
    }
    note
}

fn notes() -> Value {
    json!({
        "about": "fiction",
        "notes": [
            from(&["s1", "s3"], json!({"title": "Mara", "kind": "person",
                "text": "Mara walks past the stones, and you think she is walking away from somebody.", "links": []})),
            from(&["s2"], json!({"title": "The ferry bell", "kind": "idea",
                "text": "Jory Vale rings the bell while Mara walks.", "links": ["n1"]})),
            from(&["s4"], json!({"title": "The lantern", "kind": "question",
                "text": "Why does the lantern swing?", "links": ["n1"]})),
        ],
        "story": {"title": "The story so far", "text": "Mara walks to the ferry, where Jory Vale rings the bell."},
        "ask": {"text": "", "page": ""},
    })
}

fn one_page() -> Value {
    json!({
        "about": "fiction",
        "made": [{"text": "Mara walks past the stones.", "from": ["s1"]}],
        "things": [{"name": "Mara", "kind": "person",
            "moments": [{"text": "Mara walks past the stones.", "from": ["s1"], "ends": false}]}],
        "ties": [], "wondered": [], "changed": [], "meets": [],
    })
}

#[tokio::test]
async fn a_reader_who_only_highlights_talks_and_asks_ends_with_linked_notes_and_the_whole_book_on_one_page() {
    let world = Space::new();
    let now = now();
    world.read(ANN, "e1", "one", 4_000);
    world.read(ANN, "e1", "two", 900);
    marked(&world.db, "n1", "one", "Mara walked past the stones", now - 2 * HOUR);
    marked(&world.db, "n2", "two", "Jory Vale rang the ferry bell", now - 2 * HOUR);

    let mut spoken = Spoken::saving(world, None).await;
    spoken.reader_says(REMARK).await;
    spoken.answers("She does keep looking back.", true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "text", "text": QUESTION})).await;
    spoken.answers("The wind moves it.", true);
    let world = spoken.ends().await;

    stopped_reading(&world.db, now - HOUR);
    world.script.steps.lock().unwrap().push_back(Step::Fill(notes()));
    round(&world.api, now + HOUR).await.unwrap();
    let sent = world.script.asked.lock().unwrap()[0].whole.clone();
    for left in [
        "Mara walked past the stones",
        "Jory Vale rang the ferry bell",
        REMARK,
        QUESTION,
    ] {
        assert!(sent.contains(left), "{left}: {sent}");
    }
    let path = format!("me/notebook/books/{BOOK}");
    let journal: BookJournal = desk::get(&world, ANN, &path).await;
    let pages: Vec<(&str, &str)> = journal.pages.iter().map(|page| (&*page.title, &*page.kind)).collect();
    for page in [
        ("Mara", "person"),
        ("The ferry bell", "idea"),
        ("The lantern", "question"),
    ] {
        assert!(pages.contains(&page), "{page:?} in {pages:?}");
    }
    assert_eq!((journal.scrap_count, journal.questions.len()), (0, 1));
    let mara = journal.pages.iter().find(|page| page.title == "Mara").unwrap();
    let mara: NotePage = desk::get(&world, ANN, &format!("me/notebook/pages/{}", mara.id)).await;
    let mut linked: Vec<&str> = mara.linked_from.iter().map(|link| link.title.as_str()).collect();
    linked.sort_unstable();
    linked.dedup();
    assert_eq!(linked, ["The ferry bell", "The lantern", "The story so far"]);

    let finished = "INSERT INTO reader_finish_event(principal_id,book_id,at,source) VALUES(?,?,?,'mark')";
    world.db.execute(finished, params![ANN, BOOK, now + HOUR]).unwrap();
    world.script.steps.lock().unwrap().push_back(Step::Fill(one_page()));
    round(&world.api, now + 2 * HOUR).await.unwrap();
    let journal: BookJournal = desk::get(&world, ANN, &path).await;
    let whole = journal.pages.iter().find(|page| page.kind == "book").unwrap();
    let whole: NotePage = desk::get(&world, ANN, &format!("me/notebook/pages/{}", whole.id)).await;
    assert!(
        whole
            .blocks
            .iter()
            .any(|line| line.text == "Mara walks past the stones.")
    );
    let by_hand: i64 = world.db.query_row(BY_HAND, [], |row| row.get(0)).unwrap();
    assert_eq!((by_hand, world.script.asked.lock().unwrap().len()), (0, 2));
}

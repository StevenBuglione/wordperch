use axum::http::Method;
use rusqlite::params;
use serde_json::json;
use wordperch_contract::types::{BookJournal, NoteOperation, NotePageChangeOrigin};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Edits, Notebook as _, Operation, Outcome, PageEdit, Place, Step};
use wordperch_store::Error;

use super::super::super::ai::space::settle;
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, World, first_text};
use super::desk::{PAGES, get, page, post, send, words};
use crate::{Ports, Tested};

type Domains = Ports<Tested>;

fn note(world: &World, id: &str, href: &str, end: i32) {
    world
        .db
        .execute(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
             VALUES(?1,?2,?3,'e1',?4,0,?5,'Mara walked',?1,2,1700000000,1700000000)",
            params![id, ANN, BOOK, href, end],
        )
        .unwrap();
}

fn scraps(world: &World) -> Vec<String> {
    settle::<Tested>(&world.api.store().unwrap(), ANN, BOOK, None).unwrap();
    let mut found: Vec<String> = Notebook::scraps::<Domains>(&world.db, ANN, BOOK)
        .unwrap()
        .into_iter()
        .map(|scrap| scrap.text)
        .collect();
    found.sort();
    found
}

#[tokio::test]
async fn a_journal_gathers_notes_and_questions_until_a_page_uses_them() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    note(&world, "note-near", "one", 40);
    world.old_chat(ANN, "chat-1", "Why does the lantern swing?", "The wind.");
    world
        .db
        .execute(
            "UPDATE ai_message SET context=?1 WHERE id='chat-1-1'",
            [json!([{"kind": "book", "label": "The Lantern", "book": BOOK, "upToChapter": 3}]).to_string()],
        )
        .unwrap();
    world
        .db
        .execute(
            "INSERT INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own) VALUES('message', 'chat-1-1', 'e1', 0, 100, 1)",
            [],
        )
        .unwrap();
    let path = format!("me/notebook/books/{BOOK}");
    let journal: BookJournal = get(&world, ANN, &path).await;
    assert_eq!((journal.book.as_str(), journal.scrap_count), (BOOK, 2));
    let question = journal.scraps.iter().find(|scrap| scrap.kind == "question").unwrap();
    assert_eq!(
        (question.text.as_str(), question.thread.as_deref(), question.chapter),
        ("Why does the lantern swing?", Some("chat-1"), Some(1))
    );
    assert_eq!((question.href.as_deref(), question.start), (Some("one"), Some(100)));
    let mut used = words("b1", "The wind, she thinks.");
    used["sources"] = json!([{"kind": "message", "id": "chat-1-1", "thread": "chat-1", "chapter": 3,
        "edition": "e1", "href": "one", "start": 100}]);
    let prompt = json!({"id": "b2", "kind": "prompt", "text": "What will Mara do?"});
    post(&world, ANN, PAGES, &page("page-wind", Some(BOOK), &[used, prompt])).await;
    let journal: BookJournal = get(&world, ANN, &path).await;
    assert_eq!(
        journal.scraps.iter().map(|scrap| scrap.id.as_str()).collect::<Vec<_>>(),
        ["note-near"]
    );
    assert_eq!(
        (journal.pages[0].chapter, journal.questions[0].chapter),
        (Some(1), Some(1))
    );
    let empty: BookJournal = get(&world, BOB, &path).await;
    assert_eq!(empty.scrap_count, 0);
}

#[tokio::test]
async fn a_journal_says_where_the_chapters_without_a_number_stand() {
    let world = World::new();
    world.read(ANN, "e1", "three", 900);
    let path = format!("me/notebook/books/{BOOK}");
    let sections: Vec<String> = {
        let mut asked = world
            .db
            .prepare("SELECT href FROM reading_chapter WHERE edition_id='e1' ORDER BY number")
            .unwrap();
        let found = asked.query_map([], |r| r.get(0)).unwrap();
        found.collect::<Result<_, _>>().unwrap()
    };
    let between = "UPDATE reading_chapter SET number=NULL, title=?1 WHERE edition_id='e1' AND href=?2";
    world.db.execute(between, ["Part One", &sections[0]]).unwrap();
    world.db.execute(between, ["Interlude", &sections[2]]).unwrap();
    note(&world, "late", &sections[2], 40);
    let journal: BookJournal = get(&world, ANN, &path).await;
    let placed: Vec<_> = journal
        .unnumbered
        .iter()
        .map(|one| (one.title.as_str(), one.after))
        .collect();
    assert_eq!(placed, [("Interlude", Some(2))], "only a name that is told is placed");
    note(&world, "early", &sections[0], 40);
    let journal: BookJournal = get(&world, ANN, &path).await;
    let placed: Vec<_> = journal
        .unnumbered
        .iter()
        .map(|one| (one.title.as_str(), one.after))
        .collect();
    assert_eq!(placed, [("Part One", None), ("Interlude", Some(2))]);
}

#[tokio::test]
async fn a_model_is_given_only_scraps_the_reader_has_reached() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    note(&world, "near", "one", 40);
    note(&world, "far", "three", 40);
    world.old_chat(ANN, "chat-1", "Why does it swing?", "The wind.");
    assert_eq!(scraps(&world), ["Why does it swing?", "near"]);
    world.open_at(ANN, "e1", "one", 1);
    world.db.execute("DELETE FROM confirmed_reading_range", []).unwrap();
    assert_eq!(scraps(&world), Vec::<String>::new(), "going back hides what came later");
}

#[tokio::test]
async fn a_private_book_gives_a_model_nothing_and_takes_nothing_from_it() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    note(&world, "near", "one", 40);
    post(
        &world,
        ANN,
        PAGES,
        &page("page-wind", Some(BOOK), &[words("b1", "Hers.")]),
    )
    .await;
    world
        .db
        .execute(
            "INSERT INTO ai_book_policy(principal_id,book_id,private,revision) VALUES(?,?,1,1)",
            [ANN, BOOK],
        )
        .unwrap();
    let refused = |error: Error| matches!(error, Error::Failure("intelligence_book_private"));
    assert!(refused(Notebook::scraps::<Domains>(&world.db, ANN, BOOK).unwrap_err()));
    let edits = said(NotePageChangeOrigin::Chat, "one", 1);
    assert!(refused(
        Notebook::apply::<Domains>(&world.db, ANN, &edits, 1).unwrap_err()
    ));
    let read = Notebook::readable::<Domains>(&world.db, ANN, "page-wind");
    assert!(read.is_err() || read.unwrap().blocks.is_empty());
    let (status, _) = send(&world, ANN, Method::GET, &format!("{PAGES}/page-wind"), None).await;
    assert_eq!(status, 200, "the reader still opens it");
}

fn said(origin: NotePageChangeOrigin, id: &str, section: i32) -> Edits {
    let operation: NoteOperation =
        serde_json::from_value(json!({"type": "insert", "block": words(id, &format!("Said {id}."))})).unwrap();
    Edits {
        operation: format!("said-{id}-now"),
        origin,
        summary: None,
        notice: None,
        steps: vec![Step::Edit(PageEdit {
            page: "page-wind".to_owned(),
            revision: 1,
            operations: vec![Operation {
                operation,
                places: vec![Place {
                    book: BOOK.to_owned(),
                    edition: "e1".to_owned(),
                    section,
                    offset: 60,
                }],
            }],
        })],
    }
}

#[tokio::test]
async fn a_new_file_of_the_book_keeps_what_an_agent_wrote_behind_the_same_words() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    post(
        &world,
        ANN,
        PAGES,
        &page("page-wind", Some(BOOK), &[words("b1", "Hers.")]),
    )
    .await;
    for (id, section) in [("early", 0), ("later", 2)] {
        let done = Notebook::apply::<Domains>(&world.db, ANN, &said(NotePageChangeOrigin::Talk, id, section), 1);
        assert!(matches!(done.unwrap(), Outcome::Applied(_)));
    }
    let shown = || -> Vec<String> {
        let page = Notebook::readable::<Domains>(&world.db, ANN, "page-wind").unwrap();
        page.blocks.into_iter().map(|block| block.text).collect()
    };
    assert_eq!(shown(), ["Hers.", "Said early."]);
    let renamed = first_text().map(|(href, text)| (format!("new-{href}"), text));
    let sections: Vec<(&str, String)> = renamed
        .iter()
        .map(|(href, text)| (href.as_str(), text.clone()))
        .collect();
    world.edition("e9", BOOK, &sections);
    world
        .db
        .execute(
            "INSERT INTO reader_open_edition VALUES(?,?,'e9',9999999999)",
            [ANN, BOOK],
        )
        .unwrap();
    world.read(ANN, "e9", "new-one", 900);
    assert_eq!(shown(), ["Hers.", "Said early."]);
    world.read(ANN, "e9", "new-three", 900);
    assert_eq!(shown(), ["Hers.", "Said early.", "Said later."]);
}

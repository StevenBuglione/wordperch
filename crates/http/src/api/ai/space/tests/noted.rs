use std::time::Duration;

use axum::http::Method;
use serde_json::{Value, json};
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_notebook_api::{Draft, Edits, NewPage, Notebook as _, Place, Step as Change};

use super::super::noted::{Around, Noted, notes};
use super::script::{Step, say};
use super::world::{ANN, BOOK, OTHER_BOOK, World, citations, text_of};
use crate::api::note_pages::tests::desk::send;
use crate::{Ports, Services, Tested};

type Notebook = <Tested as Services>::Notebook;

fn keep(world: &World, id: &str, title: &str, (book, edition, offset): (&str, &str, i32), text: &str) {
    let places = vec![Place {
        book: book.to_owned(),
        edition: edition.to_owned(),
        section: 0,
        offset,
    }];
    let line = json!({"id": "line", "kind": "paragraph", "text": text});
    let page = NewPage {
        id: Some(id.to_owned()),
        title: title.to_owned(),
        kind: Some("idea".to_owned()),
        book: Some(book.to_owned()),
        layout: None,
        blocks: vec![Draft {
            block: serde_json::from_value(line).unwrap(),
            places: places.clone(),
        }],
        places,
    };
    let edits = Edits {
        operation: format!("tidied-{id}"),
        origin: NotePageChangeOrigin::Tidy,
        summary: None,
        notice: None,
        steps: vec![Change::Make(page)],
    };
    Notebook::apply::<Ports<Tested>>(&world.db, ANN, &edits, 1_000).unwrap();
}

fn hide(world: &World, book: &str) {
    let sql = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)";
    world.db.execute(sql, [ANN, book]).unwrap();
}

fn whole(world: &World) -> String {
    world.script.asked.lock().unwrap().last().unwrap().whole.clone()
}

async fn asked(world: &World, thread: &str, text: &str, answer: &'static str) -> Value {
    world.ask(ANN, thread, text, vec![say(&[answer])]).await
}

#[tokio::test]
async fn an_answer_from_a_note_searches_nothing_and_opens_the_note_at_its_line() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    let lantern = "Mara hides the lantern oil beneath the third stair.";
    keep(&world, "page-mara", "Mara's oil", (BOOK, "e1", 100), lantern);
    let thread = world.chat(ANN).await;
    let answer = asked(
        &world,
        &thread,
        "Where does Mara hide the oil?",
        "Beneath the third stair [n1].",
    )
    .await;

    let given = world.notes().unwrap();
    assert_eq!(given, format!("- [n1] \"Mara's oil\": \"{lantern}\""));
    assert_eq!(text_of(&answer), "Beneath the third stair [1].");
    assert_eq!(world.script.told.lock().unwrap().len(), 0, "no tool was needed");
    let source = &citations(&answer)[0];
    let expected = json!({"type": "citation", "n": 1, "origin": "note", "label": "Mara's oil", "quote": lantern,
        "page": "page-mara", "block": "line"});
    for (field, value) in expected.as_object().unwrap() {
        assert_eq!(&source[field], value, "{field}: {source}");
    }
    let stored: String = world
        .db
        .query_row("SELECT parts FROM ai_message WHERE role='assistant'", [], |r| r.get(0))
        .unwrap();
    assert!(!stored.contains(lantern) && !stored.contains("Mara's oil"), "{stored}");

    let path = "me/notebook/pages/page-mara";
    let edited = json!({"operationId": "mine-1234", "revision": 1, "operations": [
        {"type": "change", "block": "line", "text": "It was the fourth stair."}]});
    let (status, changed) = send(&world, ANN, Method::POST, &format!("{path}/changes"), Some(&edited)).await;
    assert_eq!(status, 200, "{changed}");
    let page = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    let named = citations(page["messages"].as_array().unwrap().last().unwrap());
    assert_eq!(named[0]["quote"], "It was the fourth stair.");
}

#[tokio::test]
async fn a_question_no_note_answers_is_sent_as_if_there_were_none() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    let thread = world.chat(ANN).await;
    asked(&world, &thread, "Who rang the bell?", "Nobody yet.").await;
    assert_eq!(world.notes(), None);
    let without = whole(&world);
    keep(&world, "page-oil", "Oil", (BOOK, "e1", 100), "Oil burns slowly.");
    keep(
        &world,
        "page-far",
        "Bell",
        (BOOK, "e1", 9_000),
        "The bell was rung by Corvane.",
    );
    keep(
        &world,
        "page-river",
        "Bell",
        (OTHER_BOOK, "e2", 100),
        "A bell under the river.",
    );
    let another = world.chat(ANN).await;
    world.db.execute("DELETE FROM ai_message", []).unwrap();
    asked(&world, &another, "Who rang the bell?", "Nobody yet.").await;
    assert_eq!(
        whole(&world),
        without,
        "a line ahead or in an unread book leaves no trace"
    );
    let open = world.chat_about(ANN, None).await;
    asked(&world, &open, "Who rang the bell?", "Nobody yet.").await;
    assert_eq!(world.notes(), None);
}

#[tokio::test]
async fn a_note_from_another_book_is_named_until_that_book_is_private() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    world.read(ANN, "e2", "one", 2_000);
    keep(
        &world,
        "page-river",
        "Ferries",
        (OTHER_BOOK, "e2", 100),
        "The ferry sinks in fog.",
    );
    let thread = world.chat(ANN).await;
    let answer = asked(
        &world,
        &thread,
        "Does the ferry sink?",
        "In fog, in your other book [n1].",
    )
    .await;
    assert!(
        world.notes().unwrap().contains("from another book"),
        "{:?}",
        world.notes()
    );
    assert_eq!(citations(&answer)[0]["page"], "page-river");
    asked(&world, &thread, "And then?", "It is raised from the fog again.").await;
    assert!(whole(&world).contains("in your other book"));

    tokio::time::sleep(Duration::from_millis(5)).await;
    hide(&world, OTHER_BOOK);
    let open = world.chat_about(ANN, None).await;
    for chat in [&thread, &world.chat(ANN).await, &open] {
        asked(&world, chat, "Does the ferry sink?", "I can't say.").await;
        let sent = whole(&world);
        assert_eq!(world.notes(), None);
        assert!(
            !sent.contains("fog"),
            "neither the note nor what was said from it: {sent}"
        );
    }
}

#[tokio::test]
async fn what_an_answer_read_in_the_notes_is_not_sent_on_once_the_book_is_private() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    world.read(ANN, "e2", "one", 2_000);
    keep(
        &world,
        "page-river",
        "Ferries",
        (OTHER_BOOK, "e2", 100),
        "The ferry sinks in fog.",
    );
    let thread = world.chat(ANN).await;
    let looks = Step::Call("list_pages", json!({}));
    let steps = vec![looks, say(&["One page says a boat sinks in fog."])];
    world.ask(ANN, &thread, "Which pages do I have?", steps).await;
    asked(&world, &thread, "And now?", "Nothing.").await;
    assert!(whole(&world).contains("fog"));
    tokio::time::sleep(Duration::from_millis(5)).await;
    hide(&world, OTHER_BOOK);
    asked(&world, &thread, "And now?", "Nothing.").await;
    assert!(!whole(&world).contains("fog"), "{}", whole(&world));
}

#[tokio::test]
async fn a_chat_without_a_book_answers_from_every_book_read() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    world.read(ANN, "e2", "one", 2_000);
    keep(&world, "page-one", "Light", (BOOK, "e1", 100), "Light is a promise.");
    keep(
        &world,
        "page-two",
        "Light",
        (OTHER_BOOK, "e2", 100),
        "Light is a warning.",
    );
    let open = world.chat_about(ANN, None).await;
    let both = "A promise in one [n1] and a warning in the other [n2].";
    let answer = asked(&world, &open, "What have I noted about light?", both).await;
    let mut pages: Vec<String> = citations(&answer)
        .iter()
        .map(|source| source["page"].as_str().unwrap().to_owned())
        .collect();
    pages.sort();
    assert_eq!(pages, ["page-one", "page-two"]);
    assert!(text_of(&answer).contains("[1]") && text_of(&answer).contains("[2]"));
}

#[tokio::test]
async fn a_spoken_question_hears_only_the_notes_of_its_own_book() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    world.read(ANN, "e2", "one", 2_000);
    keep(&world, "page-one", "Light", (BOOK, "e1", 100), "Light is a promise.");
    keep(
        &world,
        "page-two",
        "Light",
        (OTHER_BOOK, "e2", 100),
        "Light is a warning.",
    );
    let heard = notes::<Tested>(&world.db, ANN, Around::Book(BOOK), "What about light?", Noted::Spoken).unwrap();
    assert_eq!(heard.as_deref(), Some("- \"Light\": \"Light is a promise.\""));
}

#[tokio::test]
async fn what_goes_with_a_question_stays_small() {
    let world = World::new();
    world.read(ANN, "e1", "one", 2_000);
    for n in 0..20 {
        let text = format!("Light {n} {}", "falls over the stones ".repeat(30));
        keep(
            &world,
            &format!("page-light-{n}"),
            &"Light ".repeat(20),
            (BOOK, "e1", 100),
            &text,
        );
    }
    let thread = world.chat(ANN).await;
    asked(&world, &thread, "Where does the light fall?", "Everywhere.").await;
    let given = world.notes().unwrap();
    assert!(given.lines().count() <= 6 && given.chars().count() <= 1_500, "{given}");
}

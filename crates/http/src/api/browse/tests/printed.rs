use rusqlite::params;
use serde_json::{Value, json};
use wordperch_library_api::highlights::{ExportRequest, Filter, Highlights as _};
use wordperch_library_api::notebook::Notebook as _;
use wordperch_notify_api::automations::{EventRow, Record};
use wordperch_notify_api::targets::{Book, Event};

use super::stocked::{PLAIN, Stocked, Volume};
use crate::api::automations::{event, markdown_notes};

type Kept = <crate::Tested as crate::Services>::LibraryHighlights;

const FILES: [&str; 2] = ["a", "b"];
const ROWS: [(&str, i64, i64, Option<i64>); 5] = [
    ("a", 0, 100, None),
    ("a", 100, 900, Some(1)),
    ("a", 900, 2_000, Some(2)),
    ("b", 0, 50, Some(2)),
    ("b", 50, 2_000, None),
];
const PLACES: [(&str, i64, Option<i64>); 6] = [
    ("a", 10, None),
    ("a", 100, Some(1)),
    ("a", 150, Some(1)),
    ("a", 950, Some(2)),
    ("b", 10, Some(2)),
    ("b", 60, None),
];

async fn library(printed: bool) -> Stocked {
    let stocked = Stocked::with(&[Volume {
        id: "one",
        series: (10, "Harbour"),
        ..PLAIN
    }])
    .await;
    stocked.run("INSERT INTO reading_edition VALUES('one','one','sha','wp-text-1')", []);
    for href in FILES {
        stocked.run(
            "INSERT INTO reading_resource VALUES('one',?,?,'sha')",
            [href, &"word ".repeat(400)],
        );
    }
    for (href, from, to, number) in ROWS.iter().filter(|_| printed) {
        stocked.run(
            "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
             VALUES('one',?,?,?,?,1,1,0)",
            params![href, from, to, number],
        );
    }
    stocked
}

async fn post(stocked: &Stocked, path: &str, body: Value) -> Value {
    let linked = &stocked.linked;
    let reply = linked.house.call("POST", path, &linked.cookie, body).await;
    assert_eq!(reply.status, 201, "{path}: {}", reply.body);
    reply.body
}

fn chapters(list: &Value) -> Vec<Option<i64>> {
    let found = ["notes", "bookmarks", "highlights"]
        .iter()
        .find_map(|name| list[*name].as_array());
    let every = found.or_else(|| list.as_array());
    every
        .unwrap_or_else(|| panic!("no list in {list}"))
        .iter()
        .map(|one| one["chapter"].as_i64())
        .collect()
}

async fn mark_everywhere(stocked: &Stocked) -> Vec<Option<i64>> {
    let mut answered = Vec::new();
    for (href, at, _) in PLACES {
        let note = json!({"href": href, "start": at, "end": at + 4, "quote": "word", "body": "", "chapter": 9});
        let note = post(stocked, "books/one/notes", note).await;
        let mark = json!({"href": href, "offset": at, "excerpt": "word"});
        let mark = post(stocked, "books/one/bookmarks", mark).await;
        assert_eq!(mark["chapter"], note["chapter"], "{href} {at}");
        answered.push(note["chapter"].as_i64());
    }
    answered
}

#[tokio::test]
async fn notes_and_bookmarks_show_the_number_printed_at_their_place() {
    let stocked = library(true).await;
    let printed = PLACES.map(|(_, _, number)| number);
    assert_eq!(mark_everywhere(&stocked).await, printed);
    for path in ["books/one/notes", "books/one/bookmarks"] {
        assert_eq!(chapters(&stocked.get(path).await), printed, "{path}");
    }
    let mut every = chapters(&stocked.get("highlights").await);
    every.sort_unstable();
    assert_eq!(every, [None, None, Some(1), Some(1), Some(2), Some(2)]);
}

#[tokio::test]
async fn nothing_shows_a_number_until_the_contents_were_read() {
    let stocked = library(false).await;
    assert_eq!(mark_everywhere(&stocked).await, [None; 6]);
    for path in ["books/one/notes", "books/one/bookmarks"] {
        assert_eq!(chapters(&stocked.get(path).await), [None; 6], "{path}");
    }
}

fn exported(stocked: &Stocked, format: &str) -> String {
    let request = ExportRequest {
        language: wordperch_core::language::Language::English,
        format: format.to_owned(),
        filter: Filter::default(),
    };
    let (file, _) = Kept::file(&stocked.linked.house.db, &stocked.ada, &request, 0, None).unwrap();
    String::from_utf8(file).unwrap()
}

#[tokio::test]
async fn exports_and_earlier_versions_show_it_too() {
    let stocked = library(true).await;
    mark_everywhere(&stocked).await;
    let markdown = exported(&stocked, "markdown");
    let headings = |number: i64| markdown.matches(&format!("Chapter {number}")).count();
    assert!(headings(1) > 0 && headings(2) > 0 && headings(9) == 0, "{markdown}");
    let (first, second) = (markdown.find("Chapter 1"), markdown.find("Chapter 2"));
    assert!(first < second, "{markdown}");
    let table = exported(&stocked, "csv");
    assert_eq!(table.lines().count(), 7, "{table}");

    let notes = stocked.get("books/one/notes").await;
    for (note, (_, _, number)) in notes["notes"].as_array().unwrap().iter().zip(PLACES) {
        let earlier = stocked
            .get(&format!("notes/{}/revisions", note["id"].as_str().unwrap()))
            .await;
        let every = earlier.as_array().or_else(|| earlier["revisions"].as_array()).unwrap();
        assert!(every.iter().all(|one| one["chapter"].as_i64() == number), "{earlier}");
    }
}

#[tokio::test]
async fn automations_and_agents_are_told_it_too() {
    type Kept = <crate::Tested as crate::Services>::LibraryNotebook;
    let stocked = library(true).await;
    mark_everywhere(&stocked).await;
    let db = &stocked.linked.house.db;
    let mut printed = PLACES.map(|(_, _, number)| number.map(|number| i32::try_from(number).unwrap()));
    printed.sort_unstable();
    let sorted = |mut found: Vec<Option<i32>>| {
        found.sort_unstable();
        found
    };
    let written = Kept::notes_in_order(db, &stocked.ada, "one").unwrap();
    assert_eq!(sorted(written.into_iter().map(|note| note.chapter).collect()), printed);
    let recent = Kept::recent_notes(db, &stocked.ada, 50).unwrap();
    assert_eq!(sorted(recent.into_iter().map(|note| note.chapter).collect()), printed);
    stocked.run(
        "INSERT INTO ai_card_review(principal_id, note_id, note_revision) SELECT principal_id, id, 1 FROM reader_note",
        [],
    );
    let cards = Kept::cards(db, &stocked.ada, true, 50, 10).unwrap();
    assert_eq!(sorted(cards.into_iter().map(|card| card.2).collect()), printed);
}

fn told(stocked: &Stocked, kind: &str, data: &Value) -> Event {
    let row = EventRow {
        id: "event".into(),
        principal: stocked.ada.clone(),
        kind: kind.into(),
        book: "one".into(),
        data: data.as_object().unwrap().clone(),
        at: 1,
    };
    let book = Book {
        id: "one".into(),
        title: "Harbour".into(),
        authors: Vec::new(),
    };
    event::<crate::Tested>(&stocked.linked.house.db, &row, book)
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn automations_and_exported_highlights_say_a_chapters_name() {
    let stocked = library(true).await;
    stocked.run("UPDATE reading_chapter SET title='The Oiled Gate' WHERE number=1", []);
    stocked.run("UPDATE reading_chapter SET title='II.' WHERE number=2", []);
    mark_everywhere(&stocked).await;
    let notes = stocked.get("books/one/notes").await;
    let told_of: Vec<Option<String>> = notes["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| {
            let sent = told(&stocked, "highlight.created", &json!({"note": note["id"]}));
            sent.highlight.unwrap().chapter_name
        })
        .collect();
    let (gate, second) = (Some("The Oiled Gate".to_owned()), Some("Chapter 2".to_owned()));
    let names = [None, gate.clone(), gate, second.clone(), second, None];
    assert_eq!(told_of, names);

    let markdown = exported(&stocked, "markdown");
    assert_eq!(markdown.matches("— The Oiled Gate ·").count(), 2, "{markdown}");
    assert_eq!(markdown.matches("— Chapter 2 ·").count(), 2, "{markdown}");
    assert!(exported(&stocked, "csv").contains(",The Oiled Gate,word,"));

    let finished = |edition: &str| {
        let sent = told(&stocked, "chapter.completed", &json!({"href": "a", "edition": edition}));
        sent.chapter.unwrap().name
    };
    assert_eq!(finished("one").as_deref(), Some("The Oiled Gate; Chapter 2"));
    assert_eq!(finished("elsewhere"), None);

    let record = Record {
        id: "vault".into(),
        principal: stocked.ada.clone(),
        target: "markdown".into(),
        label: "Notes".into(),
        events: vec!["highlight.created".into()],
        config: serde_json::Map::new(),
        paused: false,
    };
    let db = &stocked.linked.house.db;
    let (mut written, _) = markdown_notes::<crate::Tested>(db, &record, "one").unwrap();
    let mut names = names.to_vec();
    written.sort_by(|a, b| a.chapter.cmp(&b.chapter));
    names.sort();
    assert_eq!(written.into_iter().map(|note| note.chapter).collect::<Vec<_>>(), names);

    stocked.run(
        "INSERT INTO ai_book_policy(principal_id, book_id, private, revision) VALUES(?, 'one', 1, 1)",
        [&stocked.ada],
    );
    assert_eq!(finished("one"), None);
}

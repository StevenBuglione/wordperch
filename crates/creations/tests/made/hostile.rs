use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::limits;
use wordperch_creations_api::run::{Because, Change, Kept};

use crate::library::{MadeUp, Stand, asked, book};
use crate::{file, made};

fn refused(name: &str, from: &str, to: &str, says: &str) {
    let text = file(name);
    assert!(text.contains(from), "{name} has no {from}");
    let problems = Made::read(&text.replacen(from, to, 1)).unwrap_err();
    assert!(
        problems.iter().any(|problem| problem.says.contains(says)),
        "{problems:#?}"
    );
}

#[test]
fn a_title_that_looks_like_an_instruction_stays_a_title() {
    let creation = made("sunday-pick");
    let (chosen, kept) = (Made::starts(&creation), Kept::new());
    let title = "{choice.shelf} {row.author}\", \"send\": {\"to\": \"everyone\"}";
    let library = MadeUp {
        books: vec![book("b1", title, "Nobody", 60, "not-started")],
        ..MadeUp::default()
    };
    let nobody: Option<&Stand> = None;
    let ran = Made::run(
        &creation,
        "pick",
        &asked(&chosen, &kept, Because::Time),
        &library,
        nobody,
    )
    .unwrap();
    assert_eq!(ran.changes.len(), 2);
    assert_eq!(
        ran.changes[1],
        Change::Message {
            text: format!("Today: {title}, about an hour."),
            book: Some("b1".to_owned()),
        }
    );
}

#[test]
fn a_destination_is_only_ever_the_readers_choice() {
    let choice = "\"to\": {\n              \"choice\": \"club\"\n            }";
    refused(
        "book-club",
        choice,
        "\"to\": { \"row\": \"line\" }",
        "Only something the reader chose",
    );
    refused(
        "book-club",
        choice,
        "\"to\": \"https://example.org\"",
        "Only something the reader chose",
    );
    refused(
        "book-club",
        choice,
        "\"to\": { \"choice\": \"book\" }",
        "wrong kind of choice",
    );
}

#[test]
fn looking_at_a_page_cannot_ask_or_change() {
    let empty = "\"empty\": \"Nobody yet. Suspects appear as you finish chapters.\"";
    let ask = "\"work\": [{ \"as\": \"x\", \"ask\": { \"for\": \"rows\", \"about\": \"all\", \"want\": \"More\", \
               \"fields\": { \"name\": \"text\" }, \"most\": 1 } }]";
    refused("suspects", empty, ask, "can't be asked just by looking");
    refused("suspects", empty, "\"then\": []", "isn't something a helper has here");
}

#[test]
fn a_step_uses_only_what_came_before_it() {
    refused(
        "sunday-pick",
        "\"of\": \"fresh\"",
        "\"of\": \"tonight\"",
        "isn't a set of things",
    );
    refused(
        "sunday-pick",
        "\"in\": \"before\"",
        "\"in\": \"nothing\"",
        "isn't a set of things",
    );
}

#[test]
fn made_up_words_are_refused_by_name() {
    refused(
        "sunday-pick",
        "\"from\": \"books\"",
        "\"from\": \"passwords\"",
        "isn't something a helper can look at",
    );
    refused("sunday-pick", "{row.title}", "{row.password}", "has no \"password\"");
    refused("sunday-pick", "\"pick\": {", "\"while\": {", "exactly one of");
    refused(
        "sunday-pick",
        "\"start\": 180",
        "\"start\": \"long\"",
        "can't be decided",
    );
    refused(
        "suspects",
        "\"chapter.completed\"",
        "\"server.started\"",
        "isn't something that happens",
    );
}

#[test]
fn a_list_changes_only_through_its_own_things() {
    refused(
        "word-cards",
        "\"on\": \"cards\"",
        "\"on\": \"books\"",
        "This can change only things that came from",
    );
    refused(
        "found-twice",
        "\"from\": \"books\"",
        "\"from\": \"words\"",
        "There is no \"title-key\"",
    );
}

#[test]
fn a_book_goes_only_into_a_collection_the_reader_may_change() {
    refused(
        "keep-finished",
        "\"own-collection\"",
        "\"collection\"",
        "is the wrong kind of choice here",
    );
    refused(
        "keep-finished",
        "\"choice\": \"shelf\"",
        "\"choice\": \"other\"",
        "There is no choice called",
    );
}

#[test]
fn only_a_book_that_was_just_finished_goes_in_the_diary() {
    refused(
        "reading-diary",
        "\"book.finished\"",
        "\"book.added\"",
        "Only the book that was just finished",
    );
    refused(
        "reading-diary",
        "\"kind\": \"lines\"",
        "\"kind\": \"number\"",
        "is the wrong kind of choice here",
    );
}

#[test]
fn kinds_have_to_match() {
    refused("word-cards", "\"gap\": 1,", "\"gap\": \"soon\",", "has to be a number");
    refused(
        "sunday-pick",
        "\"book\": {\n                \"row\": \"book\"",
        "\"book\": {\n                \"row\": \"title\"",
        "has to be a book",
    );
}

#[test]
fn it_can_be_only_so_long() {
    let padded = format!("{}{}", file("journey"), " ".repeat(limits::FILE));
    assert!(Made::read(&padded).is_err());
    assert!(Made::read("[").is_err());
    assert!(Made::read(&"[".repeat(20_000)).is_err());
}

#[test]
fn what_an_ai_found_is_never_shown_without_its_words() {
    let mut told: serde_json::Value = serde_json::from_str(file("suspects")).unwrap();
    let person = &mut told["shows"][0]["parts"][0]["person"];
    person.as_object_mut().unwrap().remove("words");
    let problems = Made::read(&told.to_string()).unwrap_err();
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert_eq!(problems[0].at, "shows.tv-pause.parts.0");
    assert!(problems[0].says.contains("Show the words it comes from"));
}

use serde_json::{Value, json};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Asks, ComesBack, Notebook as _, Offered, Packet, QUESTION_GONE, Tidied, Wonder};

use crate::bench::{Bench, Shelf, code};
use crate::tidying::{note, packet, scrap, tidy, with};

const DAY: i64 = 24 * 60 * 60 * 1_000;
const OATH: &str = "Mara swore on the lamp that she would light it until her brother came home.";
const CLAIM: &str = "Tobias said the storm had taken the rope, and he would not meet her eyes.";
const TRUTH: &str = "Under the boards lay the rope, cut clean, and Tobias wept when she held it up.";
const LATER: &str = "In the end it was Ilse Brandt who put out the lamp for good and rowed away.";

fn long(chapter: i64, words: &str) -> Vec<String> {
    let quiet = "The gulls went round the tower and the sea said nothing at all to anyone who asked. ".repeat(9);
    let parts = ["morning", "noon", "evening"].map(|time| format!("It was {time} in part {chapter}. {quiet}"));
    let mut parts = parts.to_vec();
    parts.insert(1, words.to_owned());
    parts
}

fn bench() -> Bench {
    let bench = Bench::new();
    for (section, words) in [
        (1, OATH),
        (2, CLAIM),
        (3, "Nobody spoke of it."),
        (4, TRUTH),
        (5, LATER),
    ] {
        for text in long(section, words) {
            bench.tell("text", "tide", &json!({"section": section, "text": text}));
        }
    }
    bench
}

fn reads(bench: &Bench, id: &str, section: i32) -> Packet {
    bench.wait(DAY);
    scrap(bench, id, section, "the gulls went round", "I like this.");
    bench.reach("tide", section, 9_000);
    packet(bench).unwrap()
}

fn notes() -> Value {
    json!({"about": "fiction", "notes": [note("", "The gulls", "idea", "You like the quiet.", &["s1"])]})
}

fn asking() -> Value {
    json!({
        "text": "Is Tobias telling the truth about the rope?",
        "choices": [{"text": "Yes, he is", "after": "you believed Tobias."}, {"text": "No", "after": "you doubted Tobias"}],
        "quote": "he would not meet her eyes",
    })
}

fn answer() -> Value {
    with(notes(), "chapter_question", asking())
}

fn saved(bench: &Bench, packet: &Packet, answer: &Value) -> Vec<&'static str> {
    let tidying = Notebook::judged(packet, answer).unwrap().unwrap();
    let done = Notebook::tidy::<Shelf>(&bench.db, "ann", packet, &tidying, bench.now()).unwrap();
    assert!(matches!(done, Tidied::Applied(_)));
    tidying.dropped
}

fn offered(bench: &Bench) -> Option<Offered> {
    Notebook::chapter_question::<Shelf>(&bench.db, "ann", "tide").unwrap()
}

fn asks(bench: &Bench) -> Asks {
    match offered(bench) {
        Some(Offered::Asks(asks)) => asks,
        other => panic!("{other:?}"),
    }
}

fn back(bench: &Bench) -> ComesBack {
    match offered(bench) {
        Some(Offered::ComesBack(back)) => back,
        other => panic!("{other:?}"),
    }
}

fn choose(bench: &Bench, id: &str, choice: Option<u8>) {
    Notebook::answer_chapter_question::<Shelf>(&bench.db, "ann", "tide", id, choice, bench.now()).unwrap();
}

fn show(bench: &Bench, id: &str, operation: &str) {
    Notebook::chapter_question_shown::<Shelf>(&bench.db, "ann", "tide", id, operation, bench.now()).unwrap();
}

fn answered() -> (Bench, String) {
    let bench = bench();
    let packet = reads(&bench, "n1", 3);
    assert_eq!(saved(&bench, &packet, &answer()), [""; 0]);
    let id = asks(&bench).id;
    show(&bench, &id, "first");
    choose(&bench, &id, Some(0));
    (bench, id)
}

fn settling() -> Value {
    json!([{"question": "w1", "text": "Tobias had cut the rope himself.", "quote": "Under the boards lay the rope, cut clean"}])
}

#[test]
fn only_a_finished_chapter_with_enough_read_is_asked_about() {
    let bench = bench();
    bench.reach("tide", 1, 9_000);
    assert_eq!(
        reads(&bench, "n1", 1).wonder.chapter,
        None,
        "the first chapter isn't finished"
    );
    let second = reads(&bench, "n2", 3);
    assert_eq!(second.wonder.chapter, Some(2));
    let asking = Notebook::asking(&second);
    assert!(asking.instructions.contains("one quiet question about chapter 2"));
    assert!(asking.schema["properties"]["chapter_question"].is_object());
    assert!(asking.schema["properties"]["settled"].is_null());
    assert!(!asking.prompt.contains("What they thought"));

    let short = Bench::new();
    for section in [1, 2] {
        short.tell(
            "text",
            "tide",
            &json!({"section": section, "text": "The lamp was lit."}),
        );
    }
    assert_eq!(
        reads(&short, "n1", 2).wonder.chapter,
        None,
        "too little was read to ask"
    );
    let asking = Notebook::asking(&packet(&short).unwrap());
    assert!(asking.schema["properties"]["chapter_question"].is_null());
}

#[test]
fn without_a_question_the_request_is_the_notes_own_and_nothing_else() {
    let (bench, _) = answered();
    let packet = reads(&bench, "n2", 5);
    assert!(packet.wonder.chapter.is_some() && !packet.wonder.unsettled.is_empty());
    let with = Notebook::asking(&packet);
    let without = Notebook::asking(&Packet {
        wonder: Wonder::default(),
        ..packet
    });
    let kept = |text: &str, parts: [&str; 2]| {
        let paragraphs = text
            .split("\n\n")
            .filter(|text| !parts.iter().any(|part| text.contains(part)));
        paragraphs.collect::<Vec<_>>().join("\n\n")
    };
    assert_eq!(
        kept(&with.instructions, ["- chapter_question:", "- settled:"]),
        without.instructions
    );
    assert!(with.prompt.contains("What they thought about earlier chapters"));
    assert!(!without.prompt.contains("What they thought"));
    assert!(with.prompt.starts_with(&without.prompt));
    let mut schema = with.schema;
    for name in with.extras {
        schema["properties"].as_object_mut().unwrap().remove(*name).unwrap();
        schema["required"]
            .as_array_mut()
            .unwrap()
            .retain(|required| required != name);
    }
    assert_eq!(schema, without.schema);
    assert_eq!(without.extras, [""; 0]);
}

#[test]
fn a_question_comes_with_the_notes_and_is_offered_until_it_was_shown_once() {
    let bench = bench();
    let packet = reads(&bench, "n1", 3);
    assert_eq!(saved(&bench, &packet, &answer()), [""; 0]);
    let asked = asks(&bench);
    assert_eq!(asked.chapter, 2);
    assert_eq!(asked.text, "Is Tobias telling the truth about the rope?");
    assert_eq!(asked.choices, ["Yes, he is", "No"]);
    assert_eq!(asks(&bench), asked, "looking at it isn't showing it");
    show(&bench, &asked.id, "first");
    assert_eq!(offered(&bench), None);
    assert_eq!(
        reads(&bench, "n2", 3).wonder.chapter,
        None,
        "each chapter is asked about once"
    );
}

#[test]
fn a_question_is_shown_with_the_printed_number_and_not_the_one_that_was_kept() {
    let bench = bench();
    let packet = reads(&bench, "n1", 3);
    saved(&bench, &packet, &answer());
    bench.prints("s2", 0, Some(12));
    assert_eq!(asks(&bench).chapter, 12);
    bench.prints("s2", 0, None);
    assert_eq!(offered(&bench), None, "a chapter without a number isn't asked about");
}

#[test]
fn a_question_waits_for_the_readers_place_and_stays_out_of_private_books() {
    let bench = bench();
    let packet = reads(&bench, "n1", 3);
    saved(&bench, &packet, &answer());
    let id = asks(&bench).id;
    bench.reach("tide", 2, 10);
    assert_eq!(offered(&bench), None);
    bench.reach("tide", 3, 9_000);
    assert!(offered(&bench).is_some());
    bench.tell("private", "tide", &json!(true));
    assert_eq!(offered(&bench), None);
    let refused = Notebook::answer_chapter_question::<Shelf>(&bench.db, "ann", "tide", &id, Some(1), bench.now());
    assert_eq!(code(refused), QUESTION_GONE);
}

#[test]
fn a_question_that_fails_a_check_is_dropped_and_the_notes_stand() {
    let alike = json!([{"text": "Yes", "after": "you agreed"}, {"text": "yes", "after": "you doubted it"}]);
    let one = json!([{"text": "Yes", "after": "you agreed"}]);
    let told = json!([{"text": "Ilse Brandt", "after": "you doubted him"}, {"text": "No", "after": "you agreed"}]);
    for (field, value, expected) in [
        (
            "quote",
            json!("the rope had been cut by a knife"),
            "tidy_quote_not_read",
        ),
        (
            "quote",
            json!("light it until her brother came home"),
            "tidy_quote_not_read",
        ),
        (
            "quote",
            json!("Ilse Brandt who put out the lamp"),
            "tidy_quote_not_read",
        ),
        (
            "text",
            json!("Will Ilse Brandt put out the lamp?"),
            "tidy_past_the_reader",
        ),
        ("text", json!("Tobias is lying."), "tidy_not_one_idea"),
        ("text", json!("Were there 77 ropes?"), "tidy_fact_not_in_the_book"),
        ("choices", alike, "tidy_choices_alike"),
        ("choices", one, "tidy_unreadable"),
        ("choices", told, "tidy_past_the_reader"),
        ("choices", json!("both"), "tidy_unreadable"),
    ] {
        let bench = bench();
        let packet = reads(&bench, "n1", 3);
        let answer = with(notes(), "chapter_question", with(asking(), field, value.clone()));
        assert_eq!(saved(&bench, &packet, &answer), [expected], "{field} {value}");
        assert_eq!(offered(&bench), None, "{field} {value}");
    }
    let bench = bench();
    let packet = reads(&bench, "n1", 3);
    let nothing = with(asking(), "text", json!(""));
    let answer = with(notes(), "chapter_question", nothing);
    assert_eq!(
        saved(&bench, &packet, &answer),
        [""; 0],
        "nothing to ask is an answer too"
    );
    assert_eq!(offered(&bench), None);
}

#[test]
fn an_answer_nobody_asked_for_is_left_alone() {
    let bench = bench();
    let packet = reads(&bench, "n1", 1);
    let answer = with(answer(), "settled", settling());
    assert_eq!(saved(&bench, &packet, &answer), ["tidy_no_such_question"]);
    assert_eq!(offered(&bench), None);
}

#[test]
fn what_the_book_says_since_comes_back_once() {
    let (bench, id) = answered();
    assert_eq!(offered(&bench), None);
    let packet = reads(&bench, "n2", 4);
    assert_eq!(packet.wonder.unsettled.len(), 1);
    let asking = Notebook::asking(&packet);
    let thought = "w1 (chapter 2) Is Tobias telling the truth about the rope? They chose: Yes, he is";
    assert!(asking.prompt.contains(thought), "{}", asking.prompt);
    assert!(asking.schema["properties"]["settled"].is_object());
    assert_eq!(saved(&bench, &packet, &with(notes(), "settled", settling())), [""; 0]);
    let came = back(&bench);
    assert_eq!((came.id.as_str(), came.chapter, came.said_in), (id.as_str(), 2, 4));
    assert_eq!(came.thought, "you believed Tobias");
    assert_eq!(came.text, "Tobias had cut the rope himself.");
    assert_eq!(came.quote, "Under the boards lay the rope, cut clean");
    assert_eq!(came.source.href, "s4");
    show(&bench, &id, "first");
    assert_eq!(back(&bench), came, "a repeat of the first showing counts for nothing");
    show(&bench, &id, "second");
    assert_eq!(offered(&bench), None);
    assert!(reads(&bench, "n3", 4).wonder.unsettled.is_empty(), "it is settled once");
}

#[test]
fn what_comes_back_goes_before_a_new_question_and_follows_the_answer() {
    let (bench, id) = answered();
    let packet = reads(&bench, "n2", 4);
    let third = json!({
        "text": "Should someone have spoken of it?",
        "choices": [{"text": "Yes", "after": "you wanted someone to speak"}, {"text": "No", "after": "you liked the silence"}],
        "quote": "Nobody spoke of it.",
    });
    let both = with(with(notes(), "settled", settling()), "chapter_question", third);
    assert_eq!(saved(&bench, &packet, &both), [""; 0]);
    assert_eq!(back(&bench).id, id);
    choose(&bench, &id, Some(1));
    assert_eq!(back(&bench).thought, "you doubted Tobias");
    choose(&bench, &id, None);
    assert_eq!(
        asks(&bench).chapter,
        3,
        "an answer that was taken back doesn't come back"
    );
    choose(&bench, &id, Some(1));
    bench.reach("tide", 3, 10);
    assert_eq!(
        offered(&bench),
        None,
        "neither is offered before the place it was written at"
    );
}

#[test]
fn a_settled_line_must_be_said_later_than_its_question() {
    for (field, value, expected) in [
        ("quote", "he would not meet her eyes", "tidy_quote_not_read"),
        ("quote", "Ilse Brandt who put out the lamp", "tidy_quote_not_read"),
        ("text", "Ilse Brandt put out the lamp.", "tidy_past_the_reader"),
        ("question", "w2", "tidy_no_such_question"),
        ("question", "q1", "tidy_no_such_question"),
    ] {
        let (bench, _) = answered();
        let packet = reads(&bench, "n2", 4);
        let mut settled = settling();
        settled[0][field] = json!(value);
        assert_eq!(
            saved(&bench, &packet, &with(notes(), "settled", settled)),
            [expected],
            "{value}"
        );
        assert_eq!(offered(&bench), None, "{value}");
    }
}

fn shown_in(bench: &Bench, book: &str, chapter: i64) {
    let id = format!("{book}-{chapter}");
    let at = bench.now();
    bench
        .db
        .execute(
            "INSERT INTO notebook_question(id, principal_id, book_id, chapter, text, choices, source, place, created_at,
                shown_at, shown_by) VALUES(?1, 'ann', ?2, ?3, 'Well?', '[]', '{}', '{}', ?4, ?4, 'x')",
            rusqlite::params![id, book, chapter, at],
        )
        .unwrap();
}

#[test]
fn three_in_a_row_without_an_answer_are_noticed_across_books() {
    let bench = bench();
    let over = || Notebook::chapter_questions_passed_over(&bench.db, "ann").unwrap();
    shown_in(&bench, "tide", 1);
    shown_in(&bench, "harbour", 1);
    assert!(!over());
    shown_in(&bench, "tide", 2);
    assert!(over());
    choose(&bench, "tide-1", Some(0));
    assert!(!over(), "one of the three was answered after all");
    shown_in(&bench, "tide", 3);
    assert!(over());
    Notebook::start_counting_chapter_questions_again(&bench.db, "ann").unwrap();
    assert!(!over(), "turned on again, the count begins anew");
    shown_in(&bench, "tide", 4);
    shown_in(&bench, "tide", 5);
    assert!(!over());
    shown_in(&bench, "tide", 6);
    assert!(over());
}

#[test]
fn a_question_travels_with_the_notebook_and_goes_when_the_notes_are_forgotten() {
    let (bench, id) = answered();
    let packet = reads(&bench, "n2", 4);
    saved(&bench, &packet, &with(notes(), "settled", settling()));
    let came = back(&bench);
    let whole = Notebook::export::<Shelf>(&bench.db, "ann", None).unwrap();
    assert_eq!(whole["chapterQuestions"][0]["id"], json!(id));
    let one = Notebook::export::<Shelf>(&bench.db, "ann", Some("harbour")).unwrap();
    assert!(one["chapterQuestions"].is_null());
    Notebook::forget_tidied::<Shelf>(&bench.db, "ann", "tide", bench.now()).unwrap();
    assert_eq!(offered(&bench), None);
    Notebook::restore(&bench.db, "ann", &whole).unwrap();
    assert_eq!(back(&bench), came);
    Notebook::restore(&bench.db, "ann", &whole).unwrap();
    let held: i64 = bench
        .db
        .query_row("SELECT count(*) FROM notebook_question", [], |r| r.get(0))
        .unwrap();
    assert_eq!(held, 1);
    let mut broken = whole;
    broken["chapterQuestions"][0]["answer"] = json!(4);
    assert_eq!(code(Notebook::restore(&bench.db, "ann", &broken)), "invalid_archive");
}

#[test]
fn a_question_that_was_never_shown_makes_room_for_the_newest() {
    let bench = bench();
    let first = reads(&bench, "n1", 3);
    saved(&bench, &first, &answer());
    let second = reads(&bench, "n2", 4);
    let third = with(
        with(asking(), "quote", json!("Nobody spoke of it.")),
        "text",
        json!("Should they have spoken of it?"),
    );
    tidy(&bench, &second, &with(notes(), "chapter_question", third)).unwrap();
    assert_eq!(asks(&bench).chapter, 3);
    show(&bench, &asks(&bench).id, "only");
    assert_eq!(offered(&bench), None, "the older one is gone");
}

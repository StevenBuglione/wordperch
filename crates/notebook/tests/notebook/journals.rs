use serde_json::{Value, json};
use wordperch_contract::types::{NotePageChangeOrigin, NoteScrap};
use wordperch_core::language::Language;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Edits, Notebook as _, Step};

use crate::bench::{Bench, START, Shelf, at, done, edit, page, placed, rewrite, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;

fn note(id: &str, section: i32, body: &str) -> Value {
    json!({"id": id, "bookId": "tide", "href": format!("s{section}"), "start": 0, "end": 10, "quote": "The lamp.",
        "body": body, "chapter": section, "createdAt": START / 1_000 + i64::from(section), "updatedAt": START / 1_000})
}

fn ids(scraps: &[NoteScrap]) -> Vec<&str> {
    scraps.iter().map(|scrap| scrap.id.as_str()).collect()
}

fn placed_at(kind: &str, id: &str, section: i64) -> Value {
    json!({"kind": kind, "id": id, "edition": "first", "href": format!("s{section}"), "start": 0, "end": 10})
}

fn from(id: &str, kind: &str, source: &str, section: i64) -> Value {
    json!({"id": id, "kind": "paragraph", "text": "From it.", "sources": [placed_at(kind, source, section)]})
}

#[test]
fn scraps_wait_until_a_page_uses_them() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    bench.tell("note", "tide", &note("n1", 1, ""));
    bench.tell("note", "tide", &note("n2", 2, "A thought."));
    bench.tell(
        "asked",
        "tide",
        &json!({"id": "q1", "text": "Who lit it?", "section": 3, "at": START + 9_000}),
    );
    let journal = || Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
    let first = journal();
    assert_eq!(ids(&first.scraps), ["q1", "n2", "n1"]);
    let kinds: Vec<&str> = first.scraps.iter().map(|scrap| scrap.kind.as_str()).collect();
    assert_eq!(kinds, ["question", "note", "highlight"]);
    assert_eq!((first.scrap_count, first.title.as_str()), (3, "The tide book"));
    let made = bench.done(
        HAND,
        vec![Step::Make(page(
            "a",
            Some("tide"),
            &[from("x", "note", "n1", 1), from("y", "message", "q1", 3)],
        ))],
    );
    assert_eq!(ids(&journal().scraps), ["n2"]);
    bench.edit("my-page-a", &[json!({"type": "remove", "block": "x"})]);
    assert_eq!(ids(&journal().scraps), ["n2", "n1"]);
    bench.undo(&made);
    assert_eq!(journal().scrap_count, 3);
}

#[test]
fn a_card_a_line_a_question_and_a_scrap_say_the_name_of_their_chapter() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    bench.prints("s5", 0, None);
    for (section, title) in [("s2", "The Oiled Gate"), ("s4", "The Tern"), ("s5", "Interlude")] {
        bench.names(section, title);
    }
    bench.tell("note", "tide", &note("n2", 2, ""));
    bench.tell("note", "tide", &note("n3", 3, ""));
    let asks = json!({"id": "asks", "kind": "prompt", "text": "Who?", "sources": [placed_at("note", "n9", 5)]});
    let blocks = [
        from("late", "note", "n7", 4),
        from("early", "note", "n8", 2),
        from("bare", "note", "n6", 3),
    ];
    let made = |id: &str, blocks: &[Value]| {
        bench.done(HAND, vec![Step::Make(page(id, Some("tide"), blocks))]);
    };
    made("a", &blocks);
    made("b", &[asks]);
    made("c", &[from("only", "note", "n5", 3), from("then", "note", "n4", 4)]);

    let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
    let card = |id: &str| {
        let card = journal.pages.iter().find(|card| card.id == id).unwrap();
        (card.chapter, card.chapter_title.as_deref())
    };
    assert_eq!(card("my-page-a"), (Some(2), Some("The Oiled Gate")));
    assert_eq!(card("my-page-b"), (None, Some("Interlude")));
    assert_eq!(
        card("my-page-c"),
        (Some(3), None),
        "a later chapter's name isn't chapter 3's"
    );
    let question = &journal.questions[0];
    assert_eq!(
        (question.chapter, question.chapter_title.as_deref()),
        (None, Some("Interlude"))
    );
    let scraps = journal.scraps.iter();
    let mut scraps: Vec<_> = scraps
        .map(|scrap| (scrap.chapter, scrap.chapter_title.as_deref()))
        .collect();
    scraps.sort_unstable();
    assert_eq!(scraps, [(Some(2), Some("The Oiled Gate")), (Some(3), None)]);

    let whole = bench.page("my-page-a");
    assert_eq!(whole.page.chapter_title.as_deref(), Some("The Oiled Gate"));
    let lines: Vec<_> = whole
        .chapter_titles
        .iter()
        .map(|named| (named.block.as_str(), named.title.as_str()))
        .collect();
    assert_eq!(lines, [("late", "The Tern"), ("early", "The Oiled Gate")]);
}

#[test]
fn a_page_given_to_a_model_names_no_chapter_since_one_may_be_ahead() {
    let bench = Bench::new();
    bench.names("s2", "The Oiled Gate");
    bench.names("s4", "The Tern");
    bench.reach("tide", 3, 0);
    let blocks = [from("ahead", "note", "n4", 4), from("read", "note", "n2", 2)];
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &blocks))]);
    let told = Notebook::readable::<Shelf>(&bench.db, "ann", "my-page-a").unwrap();
    assert_eq!((told.page.chapter, told.blocks.len()), (Some(2), 2));
    let told = json!(told).to_string();
    assert!(!told.contains("The Oiled Gate") && !told.contains("The Tern"), "{told}");
}

#[test]
fn scraps_for_a_model_stop_at_the_readers_place() {
    let bench = Bench::new();
    for section in 1..=4 {
        bench.tell("note", "tide", &note(&format!("n{section}"), section, ""));
        let asked = json!({"id": format!("q{section}"), "text": "Why?", "section": section, "at": START});
        bench.tell("asked", "tide", &asked);
    }
    let scraps = || Notebook::scraps::<Shelf>(&bench.db, "ann", "tide").unwrap();
    assert_eq!(scraps().len(), 0, "nothing is read yet");
    bench.reach("tide", 2, 10);
    let mut seen = scraps().iter().map(|scrap| scrap.id.clone()).collect::<Vec<_>>();
    seen.sort();
    assert_eq!(seen, ["n1", "n2", "q1", "q2"]);
}

#[test]
fn a_page_and_its_questions_know_their_chapter_after_every_change() {
    let bench = Bench::new();
    let question = json!({"id": "own", "kind": "prompt", "text": "Who?",
        "sources": [placed_at("message", "q", 8), placed_at("note", "n", 6)]});
    let blocks = [
        from("x", "note", "n1", 5),
        from("y", "note", "n2", 3),
        question,
        json!({"id": "bare", "kind": "prompt", "text": "Why?"}),
    ];
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &blocks))]);
    bench.done(
        HAND,
        vec![Step::Make(page(
            "b",
            Some("tide"),
            &[json!({"kind": "prompt", "text": "What?"})],
        ))],
    );
    let chapters = || {
        let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
        let of = |id: &str| journal.pages.iter().find(|page| page.id == id).unwrap().chapter;
        let asked = |text: &str| journal.questions.iter().find(|q| q.text == text).unwrap().chapter;
        assert_eq!(of("my-page-a"), bench.page("my-page-a").page.chapter);
        assert_eq!((of("my-page-b"), asked("What?")), (None, None));
        (of("my-page-a"), asked("Who?"), asked("Why?"))
    };
    assert_eq!(chapters(), (Some(3), Some(6), Some(3)));
    let removed = bench.edit("my-page-a", &[json!({"type": "remove", "block": "y"})]);
    assert_eq!(chapters(), (Some(5), Some(6), Some(5)));
    bench.undo(&removed);
    assert_eq!(chapters(), (Some(3), Some(6), Some(3)));
    let earlier = json!({"type": "change", "block": "x", "sources": [{"kind": "passage", "edition": "first", "href": "s1", "start": 0, "end": 5}]});
    let changed = bench.edit("my-page-a", &[earlier]);
    assert_eq!(chapters().0, Some(1));
    bench.undo(&changed);
    assert_eq!(chapters().0, Some(3));
}

#[test]
fn a_page_shows_the_number_the_book_prints_at_each_place() {
    let bench = Bench::new();
    bench.prints("s2", 0, None);
    bench.prints("s2", 100, Some(4));
    bench.prints("s2", 900, Some(5));
    let source = |start: i64| json!({"kind": "passage", "edition": "first", "href": "s2", "start": start, "end": start + 5, "chapter": 2});
    let block = |id: &str, source: Value| json!({"id": id, "kind": "prompt", "text": id, "sources": [source]});
    let nowhere = json!({"kind": "message", "id": "q", "chapter": 2});
    let blocks = [
        block("preface", source(0)),
        block("late", source(900)),
        block("early", source(899)),
        block("nowhere", nowhere),
    ];
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &blocks))]);
    let shown = |id: &str| bench.block("my-page-a", id).sources.unwrap()[0].chapter;
    assert_eq!(
        ["preface", "early", "late", "nowhere"].map(shown),
        [None, Some(4), Some(5), None]
    );
    let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
    assert_eq!(journal.pages[0].chapter, Some(4));
    let asked = |text: &str| journal.questions.iter().find(|q| q.text == text).unwrap().chapter;
    assert_eq!(
        (asked("late"), asked("early"), asked("preface")),
        (Some(5), Some(4), Some(4)),
        "a question without a number of its own takes its page's"
    );
    bench.prints("s2", 100, Some(7));
    assert_eq!(shown("early"), Some(7), "a number read later is right at once");
}

#[test]
fn a_question_is_open_until_it_has_an_answer() {
    let bench = Bench::new();
    let blocks = [
        json!({"id": "x", "kind": "prompt", "text": "Who?"}),
        json!({"id": "y", "kind": "prompt", "text": "Why?", "fields": {"answer": "The storm."}}),
        json!({"id": "z", "kind": "prompt", "text": "When?", "fields": {"answer": " "}}),
    ];
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &blocks))]);
    let open = || {
        let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", None).unwrap();
        journal
            .questions
            .into_iter()
            .map(|question| question.text)
            .collect::<Vec<_>>()
    };
    assert_eq!(open(), ["Who?", "When?"]);
    bench.edit(
        "my-page-a",
        &[json!({"type": "change", "block": "x", "fields": {"answer": "The keeper."}})],
    );
    assert_eq!(open(), ["When?"]);
}

#[test]
fn the_notes_tab_lists_books_with_pages_or_notes_and_joins_copies() {
    let bench = Bench::new();
    bench.tell("note", "tide", &note("n1", 1, ""));
    bench.tell("same", "tide-copy", &json!("unused"));
    bench
        .db
        .execute("UPDATE told SET value='tide' WHERE kind='same'", [])
        .unwrap();
    bench.done(
        HAND,
        vec![Step::Make(page("a", Some("tide-copy"), &[words("x", "One.")]))],
    );
    bench.done(HAND, vec![Step::Make(page("b", Some("moon"), &[]))]);
    bench.done(HAND, vec![Step::Make(page("c", None, &[]))]);
    let home = Notebook::home::<Shelf>(&bench.db, "ann", bench.now(), Language::English).unwrap();
    let recent: Vec<&str> = home.recent.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(recent, ["my-page-c", "my-page-b", "my-page-a"]);
    let books: Vec<_> = home
        .books
        .iter()
        .map(|book| (book.book.as_str(), book.pages, book.notes))
        .collect();
    assert_eq!(books, [("moon", 1, 0), ("tide", 1, 1)]);
    let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide-copy", None).unwrap();
    assert_eq!((journal.book.as_str(), journal.page_count), ("tide", 1));
}

#[test]
fn one_thing_worth_knowing_shows_until_it_is_undone_or_old() {
    let bench = Bench::new();
    let tidy = Edits {
        operation: "tidy-the-notes".to_owned(),
        origin: NotePageChangeOrigin::Tidy,
        summary: Some("Filed 2 scraps.".to_owned()),
        notice: Some("Chapter 3 answered your question.".to_owned()),
        steps: vec![Step::Make(placed(
            "a",
            Some("tide"),
            &[words("x", "One.")],
            &[at("tide", 1, 0)],
        ))],
    };
    let change = done(bench.apply(&tidy).unwrap());
    assert_eq!(change.summary.as_deref(), Some("Filed 2 scraps."));
    let known = |now| {
        Notebook::home::<Shelf>(&bench.db, "ann", now, Language::English)
            .unwrap()
            .worth_knowing
    };
    let found = known(bench.now()).unwrap();
    assert_eq!(
        (found.text.as_str(), found.page.as_str()),
        ("Chapter 3 answered your question.", "my-page-a")
    );
    assert!(known(bench.now() + 15 * 24 * 60 * 60 * 1_000).is_none());
    bench.undo(&change);
    assert!(known(bench.now()).is_none());
}

#[test]
fn scraps_come_a_page_at_a_time() {
    let bench = Bench::new();
    for n in 0..130 {
        bench.tell("note", "tide", &note(&format!("n{n:03}"), n, ""));
    }
    let (mut seen, mut next) = (Vec::new(), None);
    loop {
        let journal = Notebook::journal::<Shelf>(&bench.db, "ann", "tide", next.as_deref()).unwrap();
        assert_eq!(journal.scrap_count, 130);
        seen.extend(journal.scraps.into_iter().map(|scrap| scrap.id));
        next = journal.next;
        if next.is_none() {
            break;
        }
    }
    let mut distinct = seen.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!((seen.len(), distinct.len()), (130, 130));
    let steps = vec![Step::Make(page("a", Some("tide"), &[words("x", "One.")]))];
    bench.done(HAND, steps);
    bench.done(HAND, vec![edit("my-page-a", 1, &[rewrite("x", "Two.")], &[])]);
}

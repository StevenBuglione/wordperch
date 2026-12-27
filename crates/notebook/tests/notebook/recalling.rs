use std::time::Instant;

use serde_json::{Value, json};
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Place, Recall, Recalled, Step};

use crate::bench::{Bench, Shelf, at, page, placed, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;
const TIDY: NotePageChangeOrigin = NotePageChangeOrigin::Tidy;

fn recalled(bench: &Bench, book: Option<&str>, words: &[&str]) -> Vec<Recalled> {
    let recall = Recall {
        book: book.map(str::to_owned),
        words: words.iter().map(|word| (*word).to_owned()).collect(),
    };
    Notebook::recalled::<Shelf>(&bench.db, "ann", &recall).unwrap()
}

fn texts(found: Vec<Recalled>) -> Vec<String> {
    found.into_iter().map(|line| line.text).collect()
}

fn tidied(bench: &Bench, id: &str, book: &str, blocks: &[Value], places: &[Place]) {
    bench.done(TIDY, vec![Step::Make(placed(id, Some(book), blocks, places))]);
}

fn titled(bench: &Bench, id: &str, title: &str, book: Option<&str>, blocks: &[Value], places: &[Place]) {
    let mut new = placed(id, book, blocks, places);
    title.clone_into(&mut new.title);
    let by = if places.is_empty() { HAND } else { TIDY };
    bench.done(by, vec![Step::Make(new)]);
}

#[test]
fn a_question_finds_the_lines_that_answer_it_best_first() {
    let bench = Bench::new();
    bench.reach("tide", 3, 0);
    let blocks = [
        words("lamp", "The keeper turns the lamp every four hours."),
        words("late", "The keeper was late."),
        words("rope", "The rope is new."),
    ];
    tidied(&bench, "a", "tide", &blocks, &[at("tide", 2, 0)]);
    let found = recalled(&bench, Some("tide"), &["keeper", "turned", "lamps"]);
    assert_eq!(found.len(), 1, "half of the words or more: {found:?}");
    let line = &found[0];
    assert_eq!((line.page.as_str(), line.block.as_str()), ("my-page-a", "lamp"));
    assert_eq!((line.title.as_str(), line.by_reader), ("Page a", false));
    assert_eq!(line.rests_on, ["tide"]);
    assert_eq!(
        texts(recalled(&bench, Some("tide"), &["keeper", "lamp"])),
        ["The keeper turns the lamp every four hours.", "The keeper was late."]
    );
    for nothing in [&["whale", "harbour", "keeper"][..], &["eep"], &["ope"], &[]] {
        assert_eq!(recalled(&bench, Some("tide"), nothing), [], "{nothing:?}");
    }
}

#[test]
fn a_page_is_found_by_its_title_and_an_answered_question_by_its_answer() {
    let bench = Bench::new();
    bench.reach("tide", 3, 0);
    let place = [at("tide", 1, 0)];
    let lines = [words("one", "Keeps the lamp."), words("two", "Is afraid of rain.")];
    titled(&bench, "mara", "Mara Quill", Some("tide"), &lines, &place);
    assert_eq!(
        texts(recalled(&bench, Some("tide"), &["mara"])),
        ["Keeps the lamp.", "Is afraid of rain."]
    );
    let asked = [
        json!({"id": "open", "kind": "prompt", "text": "Why is the harbour closed?"}),
        json!({"id": "done", "kind": "prompt", "text": "Who built the harbour?", "fields": {"answer": "Her father did."}}),
    ];
    tidied(&bench, "b", "tide", &asked, &place);
    let found = texts(recalled(&bench, Some("tide"), &["harbour"]));
    assert_eq!(found, ["Who built the harbour? Her father did."]);
}

#[test]
fn a_few_lines_are_enough_and_one_page_never_fills_them() {
    let bench = Bench::new();
    bench.reach("tide", 3, 0);
    for id in ["a", "b", "c"] {
        let lines: Vec<Value> = (0..9).map(|n| words(&format!("l{n}"), &format!("Lamp {n}."))).collect();
        tidied(&bench, id, "tide", &lines, &[at("tide", 1, 0)]);
    }
    let found = recalled(&bench, Some("tide"), &["lamp"]);
    assert_eq!(found.len(), 6);
    let of = |id: &str| found.iter().filter(|line| line.page == format!("my-page-{id}")).count();
    assert!(["a", "b", "c"].into_iter().all(|id| of(id) <= 3));
}

#[test]
fn a_line_waits_for_the_reader_in_every_book_it_rests_on() {
    let bench = Bench::new();
    bench.reach("tide", 3, 0);
    bench.reach("salt", 2, 0);
    let both = [at("tide", 1, 0), at("salt", 4, 0)];
    let line = [words("x", "Both keepers leave a lamp burning.")];
    tidied(&bench, "both", "tide", &line, &both);
    tidied(
        &bench,
        "salt",
        "salt",
        &[words("x", "The lamp was a lie.")],
        &[at("salt", 5, 0)],
    );
    for book in [Some("tide"), Some("salt"), None] {
        assert_eq!(recalled(&bench, book, &["lamp"]), [], "{book:?}");
    }
    bench.reach("salt", 4, 0);
    for book in [Some("tide"), Some("salt"), None] {
        assert_eq!(
            texts(recalled(&bench, book, &["lamp"])),
            ["Both keepers leave a lamp burning."],
            "{book:?}"
        );
    }
    assert_eq!(recalled(&bench, None, &["lamp"])[0].rests_on, ["salt", "tide"]);
    bench.reach("tide", 0, 0);
    assert_eq!(recalled(&bench, None, &["lamp"]), [], "starting again hides it");
}

#[test]
fn a_private_book_leaves_no_trace_in_what_is_found() {
    let with = Bench::new();
    let without = Bench::new();
    for bench in [&with, &without] {
        bench.reach("tide", 3, 0);
        let own = [words("own", "The keeper keeps the lamp.")];
        tidied(bench, "own", "tide", &own, &[at("tide", 1, 0)]);
    }
    with.reach("diary", 9, 0);
    let place = [at("diary", 1, 0)];
    for n in 0..300 {
        let id = format!("secret-{n}");
        titled(
            &with,
            &id,
            "Lamp keeper",
            Some("diary"),
            &[words("x", "Keeper, lamp.")],
            &place,
        );
    }
    let sourced = json!({"id": "s", "kind": "paragraph", "text": "A keeper with a lamp.",
        "sources": [{"kind": "passage", "book": "diary"}]});
    tidied(
        &with,
        "mixed",
        "tide",
        &[sourced],
        &[at("tide", 1, 0), at("diary", 1, 0)],
    );
    assert!(recalled(&with, None, &["lamp"]).len() > 1);
    with.tell("private", "diary", &json!(true));
    for (book, asked) in [(None, "lamp"), (Some("tide"), "keeper"), (Some("diary"), "lamp")] {
        assert_eq!(
            texts(recalled(&with, book, &[asked])),
            texts(recalled(&without, book, &[asked])),
            "{book:?} {asked}"
        );
    }
}

#[test]
fn words_without_a_place_never_leave_their_own_book() {
    let bench = Bench::new();
    bench.reach("tide", 3, 0);
    bench.reach("salt", 3, 0);
    let mine = [words("x", "The lamp was his all along.")];
    titled(&bench, "mine", "He did it", Some("salt"), &mine, &[]);
    bench.done(
        HAND,
        vec![Step::Make(page("loose", None, &[words("x", "Buy a lamp.")]))],
    );
    assert_eq!(
        texts(recalled(&bench, Some("salt"), &["lamp"])),
        ["The lamp was his all along."]
    );
    assert_eq!(recalled(&bench, Some("tide"), &["lamp"]), []);
    assert_eq!(texts(recalled(&bench, None, &["lamp"])), ["Buy a lamp."]);

    let placed = json!({"type": "insert", "block": words("y", "Salt keeps the lamp dry.")});
    let add = crate::bench::edit("my-page-mine", 1, &[placed], &[at("salt", 1, 0)]);
    bench.done(TIDY, vec![add]);
    let found = recalled(&bench, Some("tide"), &["lamp"]);
    assert_eq!(texts(found.clone()), ["Salt keeps the lamp dry."]);
    assert_eq!(found[0].title, "", "the reader's own title may tell what happens");
    assert_eq!(recalled(&bench, Some("tide"), &["did"]), []);
}

#[test]
fn another_readers_notes_are_never_found() {
    let bench = Bench::new();
    let new = Step::Make(page("bob", None, &[words("x", "The lamp.")]));
    let edits = wordperch_notebook_api::Edits::by_hand("bobs-page-1".to_owned(), new);
    Notebook::apply::<Shelf>(&bench.db, "bob", &edits, bench.now()).unwrap();
    assert_eq!(recalled(&bench, None, &["lamp"]), []);
}

#[test]
fn the_right_line_is_found_quickly_among_ten_thousand_pages() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    let copied = |table: &str, id: &str, place: &str| {
        let names: Vec<String> = bench
            .db
            .prepare("SELECT name FROM pragma_table_info(?) WHERE name<>'row'")
            .unwrap()
            .query_map([table], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let taken = names.iter().map(|name| match name.as_str() {
            "id" if table == "notebook_page" => "'many-' || n.value".to_owned(),
            "page_id" => "'many-' || n.value".to_owned(),
            "title" => "'Note ' || n.value || ' on the keeper'".to_owned(),
            "text" => "'The keeper saw ship ' || n.value || ' pass the harbour while the lamp was turning.'".to_owned(),
            name => format!("t.{name}"),
        });
        let sql = format!(
            "INSERT INTO {table}({}) SELECT {} FROM {table} t, json_each(?) n WHERE t.{id}='my-page-{place}'",
            names.join(","),
            taken.collect::<Vec<_>>().join(",")
        );
        let numbers: Vec<i64> = (0..9_998).collect();
        bench.db.execute(&sql, [json!(numbers).to_string()]).unwrap();
    };
    let blocks: Vec<Value> = (0..3).map(|n| words(&format!("b{n}"), "One.")).collect();
    tidied(&bench, "seed", "tide", &blocks, &[at("tide", 1, 0)]);
    copied("notebook_page", "id", "seed");
    copied("notebook_block", "page_id", "seed");
    let answer = [words("x", "Mara hid the brass key under the third step.")];
    tidied(&bench, "key", "tide", &answer, &[at("tide", 2, 0)]);

    let asked: [&[&str]; 3] = [
        &["mara", "hide", "brass", "key"],
        &["keeper", "lamp", "harbour"],
        &["whale", "keeper", "zebra"],
    ];
    assert_eq!(recalled(&bench, Some("tide"), asked[0])[0].page, "my-page-key");
    let timed = |what: &str, words: &[&str]| {
        let started = Instant::now();
        for _ in 0..5 {
            recalled(&bench, Some("tide"), words);
        }
        let each = started.elapsed().as_millis() / 5;
        println!("{what} {words:?} among 10,000 pages: {each} ms");
        assert!(each < 2_000, "{what} {words:?} took {each} ms");
    };
    for words in asked {
        timed("found", words);
    }
    bench.reach("tide", 0, 0);
    assert_eq!(recalled(&bench, None, asked[1]), []);
    timed("all ahead", asked[1]);
    bench.tell("private", "tide", &json!(true));
    assert_eq!(recalled(&bench, None, asked[1]), []);
    timed("all private", asked[1]);
}

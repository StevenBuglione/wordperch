use serde_json::{Value, json};
use wordperch_contract::types::{NotePageChangeOrigin, NotePair};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Packet, Step};

use crate::bench::{Bench, Shelf, at, code, edit, placed, words};
use crate::tidying::{first_answer, note, packet, pages, scrap, session, tidy, titled, with};

const LINE: &str = "A promise to a brother binds longer than iron.";
const QUOTE: &str = "He had promised his brother the ledger, and he kept it shut.";
const WHY: &str = "Both keep a promise to a brother, one with a lamp and one with silence.";
const ENDING: &str = "At last Corvane Holt burned the ledger and told everyone.";

fn passage(id: &str, section: i64, text: &str) -> Value {
    json!({"id": id, "kind": "passage", "text": text, "sources": [
        {"kind": "passage", "book": "ledger", "edition": "first", "href": format!("s{section}"), "start": 10,
            "end": 60, "chapter": section}]})
}

fn other_book(bench: &Bench) {
    for (section, text) in [(1, QUOTE), (5, ENDING)] {
        bench.tell("text", "ledger", &json!({"section": section, "text": text}));
    }
    bench.reach("ledger", 2, 0);
    let blocks = [words("line", LINE), passage("said", 1, QUOTE)];
    let page = placed("oath", Some("ledger"), &blocks, &[at("ledger", 2, 0)]);
    bench.done(NotePageChangeOrigin::Tidy, vec![Step::Make(page)]);
}

fn shelves() -> Bench {
    let bench = session();
    scrap(
        &bench,
        "n9",
        1,
        "She had promised her brother",
        "A promise to a brother again.",
    );
    other_book(&bench);
    bench
}

fn paired(why: &str) -> Value {
    with(
        first_answer(),
        "across",
        json!([{"note": "n1", "line": "o1", "why": why}]),
    )
}

fn pairs(bench: &Bench, page: &str) -> Vec<NotePair> {
    Notebook::pairs::<Shelf>(&bench.db, "ann", page).unwrap()
}

fn mara(bench: &Bench) -> String {
    titled(&pages(bench), "Mara").page.id.clone()
}

fn kept() -> (Bench, String) {
    let bench = shelves();
    tidy(&bench, &packet(&bench).unwrap(), &paired(WHY)).unwrap();
    let page = mara(&bench);
    assert_eq!(pairs(&bench, &page).len(), 1);
    (bench, page)
}

fn dropped(packet: &Packet, answer: &Value) -> Vec<&'static str> {
    Notebook::judged(packet, answer).unwrap().unwrap().dropped
}

#[test]
fn a_pair_shows_both_passages_and_one_sentence_from_either_page() {
    let bench = shelves();
    let packet = packet(&bench).unwrap();
    let asking = Notebook::asking(&packet);
    let told = format!(
        "# Lines they kept from other books\n\no1 (from The ledger book) The note: {LINE} The book: \"{QUOTE}\""
    );
    assert!(asking.prompt.contains(&told), "{}", asking.prompt);
    assert!(asking.instructions.contains("- across:"));
    tidy(&bench, &packet, &paired(WHY)).unwrap();

    let page = mara(&bench);
    let pair = pairs(&bench, &page).remove(0);
    assert_eq!(pair.why, WHY);
    assert_eq!(
        (pair.here.page.as_str(), pair.here.quote.as_str(), pair.here.chapter),
        (page.as_str(), "a promise was a promise", Some(1))
    );
    assert_eq!(pair.here.block, bench.page(&page).blocks[0].id);
    assert_eq!(
        (pair.there.book.as_str(), pair.there.book_title.as_str()),
        ("ledger", "The ledger book")
    );
    assert_eq!((pair.there.block.as_str(), pair.there.quote.as_str()), ("line", QUOTE));
    let from_there = pairs(&bench, "my-page-oath").remove(0);
    assert_eq!((from_there.here, from_there.there), (pair.there, pair.here));
}

#[test]
fn without_a_related_line_the_request_is_what_it_was() {
    let bench = session();
    let packet = packet(&bench).unwrap();
    assert_eq!(packet.elsewhere, []);
    let asking = Notebook::asking(&packet);
    assert!(!asking.instructions.contains("across") && !asking.prompt.contains("other books"));
    assert!(asking.schema["properties"]["across"].is_null());
}

#[test]
fn a_removed_pair_never_comes_back() {
    let (bench, page) = kept();
    let id = pairs(&bench, &page).remove(0).id;
    let remove = |reader: &str| Notebook::remove_pair(&bench.db, reader, &id, bench.now());
    assert_eq!(code(remove("bob")), "notebook_page_not_found");
    let mut touched = remove("ann").unwrap();
    touched.sort();
    let mut both = vec![page.clone(), "my-page-oath".to_owned()];
    both.sort();
    assert_eq!(touched, both);
    remove("ann").unwrap();
    assert_eq!((pairs(&bench, &page), pairs(&bench, "my-page-oath")), (vec![], vec![]));
    let left: String = bench
        .db
        .query_row("SELECT why || quote || other_quote FROM notebook_pair", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(left, "", "its words are gone");

    scrap(
        &bench,
        "n10",
        1,
        "a promise was a promise",
        "The promise to her brother.",
    );
    let packet = packet(&bench).unwrap();
    let at = packet.pages.iter().position(|held| held.id == page).unwrap() + 1;
    let again = with(
        note(&format!("p{at}"), "", "person", "Mara keeps her promise.", &["s1"]),
        "quote",
        json!("a promise was a promise"),
    );
    let across = json!([{"note": "n1", "line": "o1", "why": WHY}]);
    let answer = json!({"about": "fiction", "notes": [again], "across": across});
    tidy(&bench, &packet, &answer).unwrap();
    assert_eq!(pairs(&bench, &page), [], "the same two pages");

    let archive = Notebook::export::<Shelf>(&bench.db, "ann", None).unwrap();
    bench.db.execute("DELETE FROM notebook_page", []).unwrap();
    Notebook::restore(&bench.db, "ann", &archive).unwrap();
    assert_eq!(pairs(&bench, &page), []);
    let removed = "SELECT count(*) FROM notebook_pair WHERE removed_at IS NOT NULL";
    let removed: i64 = bench.db.query_row(removed, [], |r| r.get(0)).unwrap();
    assert_eq!(removed, 1, "and it is still remembered after a restore");
}

#[test]
fn a_pair_is_shown_only_as_far_as_the_reader_is_in_both_books() {
    for (book, back, forth) in [("tide", 1, 2), ("ledger", 1, 2)] {
        let (bench, page) = kept();
        bench.reach(book, back, 0);
        assert_eq!(
            (pairs(&bench, &page), pairs(&bench, "my-page-oath")),
            (vec![], vec![]),
            "{book}"
        );
        bench.reach(book, forth, 900);
        assert_eq!(pairs(&bench, &page).len(), 1, "{book}");
    }
    let bench = shelves();
    bench.reach("ledger", 1, 0);
    assert_eq!(
        packet(&bench).unwrap().elsewhere,
        [],
        "nor is such a line given to a model"
    );
}

#[test]
fn a_sentence_that_tells_what_is_ahead_in_either_book_makes_no_pair() {
    let bench = shelves();
    let packet = packet(&bench).unwrap();
    let ours = paired("Both promises end when Ilse Brandt puts out the light.");
    assert_eq!(dropped(&packet, &ours), ["tidy_past_the_reader"]);
    let theirs = paired("Mara keeps hers, and Corvane Holt will break the other.");
    tidy(&bench, &packet, &theirs).unwrap();
    assert_eq!(pairs(&bench, &mara(&bench)), []);
}

#[test]
fn a_private_book_is_in_no_request_and_no_pair() {
    let (bench, page) = kept();
    bench.tell("private", "ledger", &json!(true));
    assert_eq!((pairs(&bench, &page), pairs(&bench, "my-page-oath")), (vec![], vec![]));

    let bench = shelves();
    let before = packet(&bench).unwrap();
    bench.tell("private", "ledger", &json!(true));
    let packet = packet(&bench).unwrap();
    assert_eq!(packet.elsewhere, []);
    assert!(!Notebook::asking(&packet).prompt.contains("ledger"));
    tidy(&bench, &before, &paired(WHY)).unwrap();
    bench.db.execute("DELETE FROM told WHERE kind='private'", []).unwrap();
    assert_eq!(
        pairs(&bench, &mara(&bench)),
        [],
        "made private while the answer was on its way"
    );
}

#[test]
fn a_pair_that_cant_be_used_is_left_out_and_the_notes_are_kept() {
    let bench = shelves();
    let packet = packet(&bench).unwrap();
    let pair = |note: &str, line: &str, why: &str| {
        let across = json!([{"note": note, "line": line, "why": why}]);
        dropped(&packet, &with(first_answer(), "across", across))
    };
    assert_eq!(pair("n1", "o9", WHY), ["tidy_no_such_line"]);
    assert_eq!(pair("p1", "o1", WHY), ["tidy_no_such_page"]);
    assert_eq!(pair("n3", "o1", WHY), ["tidy_no_passage_to_show"], "a question");
    assert_eq!(pair("n1", "o1", ""), ["tidy_not_one_idea"]);
    assert_eq!(
        pair("n1", "o1", "Both say \u{201c}never look back\u{201d}."),
        ["tidy_quote_not_read"]
    );
    let twice = json!([{"note": "n1", "line": "o1", "why": WHY}, {"note": "n2", "line": "o1", "why": WHY}]);
    assert_eq!(
        dropped(&packet, &with(first_answer(), "across", twice)),
        ["tidy_too_much"]
    );
}

#[test]
fn another_book_is_named_nowhere_else_in_the_notes() {
    let bench = shelves();
    let odd = [
        words("name", "Peregrine Voss keeps a promise to a brother."),
        passage(
            "p",
            1,
            "\u{201c}To my brother,\u{201d} said Peregrine Voss, and the promise held.",
        ),
    ];
    let page = placed("voss", Some("ledger"), &odd, &[at("ledger", 1, 0)]);
    bench.done(NotePageChangeOrigin::Tidy, vec![Step::Make(page)]);
    let packet = packet(&bench).unwrap();
    let answer = json!({"about": "fiction", "notes": [
        note("", "Mara", "person", "Mara keeps promises like Peregrine Voss does.", &["s1"])]});
    assert_eq!(Notebook::judged(&packet, &answer), Err("tidy_other_book_out_of_place"));
}

#[test]
fn a_pair_goes_with_its_line_its_page_and_what_was_written_by_wordperch() {
    let (bench, page) = kept();
    let revision = bench.page("my-page-oath").page.revision;
    let gone = [json!({"type": "remove", "block": "line"})];
    let change = bench.done(
        NotePageChangeOrigin::Reader,
        vec![edit("my-page-oath", revision, &gone, &[])],
    );
    assert_eq!(pairs(&bench, &page), []);
    bench.undo(&change);
    assert_eq!(pairs(&bench, &page).len(), 1);
    let change = bench.done(
        NotePageChangeOrigin::Reader,
        vec![Step::Delete("my-page-oath".to_owned())],
    );
    assert_eq!(pairs(&bench, &page), []);
    bench.undo(&change);
    assert_eq!(pairs(&bench, &page).len(), 1);

    let archive = Notebook::export::<Shelf>(&bench.db, "ann", None).unwrap();
    let one = Notebook::export::<Shelf>(&bench.db, "ann", Some("tide")).unwrap();
    assert!(
        !one.to_string().contains(QUOTE),
        "one book's file holds no other book's words"
    );
    bench.db.execute("DELETE FROM notebook_page", []).unwrap();
    Notebook::restore(&bench.db, "ann", &archive).unwrap();
    assert_eq!(pairs(&bench, &page)[0].why, WHY);
    Notebook::forget_tidied::<Shelf>(&bench.db, "ann", "ledger", bench.now()).unwrap();
    let left: i64 = bench
        .db
        .query_row("SELECT count(*) FROM notebook_pair", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

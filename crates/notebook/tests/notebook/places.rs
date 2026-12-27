use serde_json::{Value, json};
use wordperch_contract::types::{NoteAuthor, NotePage, NotePageChangeOrigin};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Place, Step};

use crate::bench::{Bench, Shelf, at, code, edit, page, placed, rewrite, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;
const CHAT: NotePageChangeOrigin = NotePageChangeOrigin::Chat;
const TIDY: NotePageChangeOrigin = NotePageChangeOrigin::Tidy;

fn readable(bench: &Bench, id: &str) -> NotePage {
    Notebook::readable::<Shelf>(&bench.db, "ann", id).unwrap()
}

fn shown(bench: &Bench, id: &str) -> Vec<String> {
    readable(bench, id).blocks.into_iter().map(|block| block.text).collect()
}

fn insert(id: &str, text: &str) -> Value {
    json!({"type": "insert", "block": words(id, text)})
}

#[test]
fn a_model_reads_only_what_the_reader_has_reached() {
    let bench = Bench::new();
    bench.reach("tide", 3, 100);
    bench.done(
        CHAT,
        vec![Step::Make(placed(
            "a",
            Some("tide"),
            &[words("x", "Early.")],
            &[at("tide", 1, 0)],
        ))],
    );
    bench.done(
        CHAT,
        vec![edit("my-page-a", 1, &[insert("y", "Now.")], &[at("tide", 3, 100)])],
    );
    bench.done(
        CHAT,
        vec![edit(
            "my-page-a",
            1,
            &[insert("z", "The keeper did it.")],
            &[at("tide", 3, 101)],
        )],
    );
    bench.edit("my-page-a", &[insert("mine", "I wonder.")]);
    assert_eq!(shown(&bench, "my-page-a"), ["Early.", "Now.", "I wonder."]);
    assert!(!readable(&bench, "my-page-a").page.preview.contains("keeper"));
    assert_eq!(bench.texts("my-page-a").len(), 4, "the reader sees the whole page");
    bench.reach("tide", 4, 0);
    assert_eq!(shown(&bench, "my-page-a").len(), 4);
    bench.reach("tide", 1, 0);
    assert_eq!(
        shown(&bench, "my-page-a"),
        ["Early.", "I wonder."],
        "starting again hides what is ahead"
    );
}

#[test]
fn a_place_only_moves_forward_when_an_agent_changes_a_block() {
    let bench = Bench::new();
    bench.reach("tide", 2, 0);
    bench.done(
        CHAT,
        vec![Step::Make(placed(
            "a",
            Some("tide"),
            &[words("x", "One.")],
            &[at("tide", 2, 0)],
        ))],
    );
    bench.done(
        CHAT,
        vec![edit("my-page-a", 1, &[rewrite("x", "Two.")], &[at("tide", 5, 0)])],
    );
    assert_eq!(shown(&bench, "my-page-a").len(), 0);
    bench.done(
        CHAT,
        vec![edit("my-page-a", 2, &[rewrite("x", "Three.")], &[at("tide", 1, 0)])],
    );
    assert_eq!(
        shown(&bench, "my-page-a").len(),
        0,
        "later words may still rest on what came before"
    );
    bench.edit("my-page-a", &[rewrite("x", "Mine.")]);
    assert_eq!(
        shown(&bench, "my-page-a").len(),
        0,
        "the reader's changes keep the place"
    );
}

#[test]
fn an_agent_must_say_how_far_its_words_reach() {
    let bench = Bench::new();
    let missing = "notebook_place_required";
    for origin in [CHAT, TIDY, NotePageChangeOrigin::Talk] {
        let make = Step::Make(page("a", Some("tide"), &[words("x", "One.")]));
        assert_eq!(code(bench.by(origin, vec![make])), missing);
        let source = json!({"kind": "paragraph", "text": "One.", "sources": [{"kind": "passage", "book": "tide"}]});
        assert_eq!(
            code(bench.by(origin, vec![Step::Make(page("a", None, &[source]))])),
            missing
        );
    }
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &[words("x", "One.")]))]);
    for operation in [insert("y", "Two."), json!({"type": "title", "title": "Spoiled"})] {
        assert_eq!(
            code(bench.by(CHAT, vec![edit("my-page-a", 1, &[operation], &[])])),
            missing
        );
    }
}

#[test]
fn a_place_follows_the_reader_into_another_edition() {
    let bench = Bench::new();
    let second = |section| Place {
        edition: "second".to_owned(),
        ..at("tide", section, 0)
    };
    bench.done(
        CHAT,
        vec![Step::Make(placed(
            "a",
            Some("tide"),
            &[words("x", "One.")],
            &[at("tide", 2, 0)],
        ))],
    );
    bench.tell("here", "tide", &json!(second(2)));
    assert_eq!(shown(&bench, "my-page-a").len(), 0);
    bench.tell("here", "tide", &json!(second(3)));
    assert_eq!(shown(&bench, "my-page-a"), ["One."]);
    bench.tell(
        "here",
        "tide",
        &json!({"book": "tide", "edition": "third", "section": 9, "offset": 0}),
    );
    assert_eq!(
        shown(&bench, "my-page-a").len(),
        0,
        "a place that can't be found in this edition stays hidden"
    );
}

#[test]
fn a_book_kept_from_ai_is_closed_to_every_agent() {
    let bench = Bench::new();
    bench.reach("tide", 9, 0);
    bench.reach("moon", 9, 0);
    let on_tide =
        json!({"id": "t", "kind": "paragraph", "text": "On tide.", "sources": [{"kind": "passage", "book": "tide"}]});
    bench.done(HAND, vec![Step::Make(page("a", Some("tide"), &[words("x", "One.")]))]);
    bench.done(
        HAND,
        vec![Step::Make(page(
            "b",
            None,
            &[words("x", "Both."), on_tide, link("l", "my-page-a")],
        ))],
    );
    bench.tell("private", "tide", &json!(true));
    let private = "intelligence_book_private";
    assert_eq!(
        code(Notebook::readable::<Shelf>(&bench.db, "ann", "my-page-a")),
        private
    );
    assert_eq!(code(Notebook::scraps::<Shelf>(&bench.db, "ann", "tide")), private);
    for origin in [CHAT, TIDY, NotePageChangeOrigin::Talk] {
        for step in [
            edit("my-page-a", 1, &[insert("y", "Two.")], &[at("tide", 1, 0)]),
            edit("my-page-b", 1, &[insert("y", "Two.")], &[at("tide", 1, 0)]),
            Step::Make(placed("c", Some("tide"), &[], &[at("tide", 1, 0)])),
            Step::Delete("my-page-a".to_owned()),
        ] {
            assert_eq!(code(bench.by(origin, vec![step])), private);
        }
    }
    let read = readable(&bench, "my-page-b");
    assert_eq!(
        read.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        ["x", "l"]
    );
    assert_eq!(read.links.len(), 0, "not even its page's title");
    bench.edit("my-page-a", &[insert("y", "By hand.")]);
    assert_eq!(bench.texts("my-page-a"), ["One.", "By hand."]);
}

fn link(id: &str, page: &str) -> Value {
    json!({"id": id, "kind": "link", "text": "", "fields": {"id": page}})
}

#[test]
fn links_and_titles_ahead_of_the_reader_stay_hidden() {
    let bench = Bench::new();
    bench.reach("tide", 1, 0);
    let (now, later) = ([at("tide", 1, 0)], [at("tide", 7, 0)]);
    bench.done(
        CHAT,
        vec![Step::Make(placed(
            "b",
            Some("tide"),
            &[words("x", "The culprit.")],
            &later,
        ))],
    );
    bench.done(
        CHAT,
        vec![Step::Make(placed("a", Some("tide"), &[link("l", "my-page-b")], &now))],
    );
    bench.done(
        CHAT,
        vec![edit(
            "my-page-b",
            1,
            &[json!({"type": "insert", "block": link("m", "my-page-a")})],
            &later,
        )],
    );
    assert_eq!(readable(&bench, "my-page-a").links.len(), 0);
    assert_eq!(readable(&bench, "my-page-a").linked_from.len(), 0);
    assert_eq!(readable(&bench, "my-page-b").page.title, "");
    bench.reach("tide", 7, 0);
    assert_eq!(readable(&bench, "my-page-a").links.len(), 1);
    assert_eq!(readable(&bench, "my-page-a").linked_from.len(), 1);
    assert_eq!(readable(&bench, "my-page-b").page.title, "Page b");
}

#[test]
fn a_picture_the_reader_kept_from_a_private_book_is_not_shown_to_a_model_on_another_books_page() {
    let bench = Bench::new();
    bench.reach("tide", 3, 0);
    bench.make("a", &[words("x", "The keeper keeps the lamp.")]);
    let picture = json!({"id": "p", "kind": "picture", "text": "Mara, tied to the lamp.",
        "fields": {"plain": "Mara, tied to the lamp.", "messages": [{"version": "v0.10"}]},
        "sources": [{"kind": "passage", "book": "diary"}]});
    bench.edit(
        "my-page-a",
        &[json!({"type": "insert", "block": picture, "after": "x"})],
    );
    let kept = bench.page("my-page-a").blocks.pop().unwrap();
    assert_eq!((kept.kind.as_str(), kept.author), ("picture", NoteAuthor::Reader));
    assert_eq!(kept.fields.unwrap()["messages"], json!([{"version": "v0.10"}]));
    assert_eq!(
        shown(&bench, "my-page-a"),
        ["The keeper keeps the lamp.", "Mara, tied to the lamp."]
    );
    bench.tell("private", "diary", &json!(true));
    assert_eq!(shown(&bench, "my-page-a"), ["The keeper keeps the lamp."]);
    assert_eq!(bench.texts("my-page-a").len(), 2, "the reader still sees it");
}

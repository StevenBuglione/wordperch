use serde_json::json;
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Search, Step};

use crate::bench::{Bench, Shelf, code, edit, page, rewrite, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;
const TIDY: NotePageChangeOrigin = NotePageChangeOrigin::Tidy;
const MONTH: i64 = 31 * 24 * 60 * 60 * 1_000;

#[test]
fn one_undo_puts_back_every_page_a_change_touched() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one"), words("y", "two")]);
    bench.make("b", &[words("x", "three")]);
    let before = (bench.texts("my-page-a"), bench.texts("my-page-b"));
    let change = bench.done(
        NotePageChangeOrigin::Chat,
        vec![
            edit(
                "my-page-a",
                1,
                &[
                    json!({"type": "remove", "block": "y"}),
                    rewrite("x", "ONE"),
                    json!({"type": "title", "title": "Renamed"}),
                    json!({"type": "layout", "layout": "wide"}),
                ],
                &[],
            ),
            edit(
                "my-page-b",
                1,
                &[json!({"type": "insert", "block": words("n", "new"), "before": "x"})],
                &[],
            ),
            Step::Make(page("c", None, &[words("x", "made")])),
        ],
    );
    let undone = bench.undo(&change);
    assert_eq!((bench.texts("my-page-a"), bench.texts("my-page-b")), before);
    let card = bench.page("my-page-a").page;
    assert_eq!(
        (card.title.as_str(), card.layout.as_str(), card.revision),
        ("Page a", "plain", 3)
    );
    assert_eq!(undone.removed, ["my-page-c"]);
    assert!(undone.kept.is_empty() && undone.change.undone_at.is_some());
    assert_eq!(
        code(Notebook::page(&bench.db, "ann", "my-page-c")),
        "notebook_page_not_found"
    );
}

#[test]
fn an_undo_leaves_what_was_edited_since_and_names_it() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one"), words("y", "two"), words("z", "three")]);
    let change = bench.edit(
        "my-page-a",
        &[rewrite("x", "ONE"), rewrite("y", "TWO"), rewrite("z", "THREE")],
    );
    bench.edit(
        "my-page-a",
        &[rewrite("y", "Mine now"), json!({"type": "remove", "block": "z"})],
    );
    let undone = bench.undo(&change);
    assert_eq!(bench.texts("my-page-a"), ["one", "Mine now"]);
    let kept: Vec<_> = undone
        .kept
        .iter()
        .map(|kept| (kept.block.as_deref(), kept.text.as_str()))
        .collect();
    assert_eq!(kept, [(Some("y"), "Mine now"), (Some("z"), "")]);
}

#[test]
fn what_a_page_is_about_changes_by_hand_and_goes_back() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "Mara keeps the lamp.")]);
    let about = |kind: &str| json!({"type": "kind", "kind": kind});
    let shown = || bench.page("my-page-a").page.kind;
    assert_eq!(shown(), "page");
    let person = bench.edit(
        "my-page-a",
        &[about("person"), rewrite("x", "Mara keeps the lamp lit.")],
    );
    assert_eq!(shown(), "person");
    assert_eq!(bench.undo(&person).kept, []);
    assert_eq!(
        (shown().as_str(), bench.texts("my-page-a")),
        ("page", vec!["Mara keeps the lamp.".to_owned()])
    );
    let person = bench.edit("my-page-a", &[about("person")]);
    bench.edit("my-page-a", &[about("idea")]);
    let kept = bench.undo(&person).kept;
    assert_eq!((kept[0].what.as_str(), kept[0].text.as_str()), ("kind", "idea"));
    assert_eq!(shown(), "idea");
    assert!(bench.page("my-page-a").page.kind_can_change);
}

#[test]
fn a_page_the_reader_said_is_about_somebody_survives_undoing_its_making() {
    let bench = Bench::new();
    let made = bench.done(TIDY, vec![Step::Make(page("a", None, &[words("x", "one")]))]);
    bench.edit("my-page-a", &[json!({"type": "kind", "kind": "person"})]);
    assert_eq!(bench.undo(&made).kept[0].what, "page");
    assert_eq!(bench.page("my-page-a").page.kind, "person");
}

#[test]
fn undoing_twice_changes_nothing_more() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one"), words("y", "two")]);
    let change = bench.edit(
        "my-page-a",
        &[json!({"type": "remove", "block": "y"}), rewrite("x", "ONE")],
    );
    let first = bench.undo(&change);
    bench.edit("my-page-a", &[json!({"type": "remove", "block": "y"})]);
    let again = bench.undo(&change);
    assert_eq!(
        bench.texts("my-page-a"),
        ["one"],
        "what the reader removed afterwards stays removed"
    );
    assert_eq!(again.change.undone_at, first.change.undone_at);
    assert_eq!(again.kept, first.kept);
    assert_eq!(bench.page("my-page-a").page.revision, 4);
}

#[test]
fn an_edit_left_alone_can_be_undone_once_nothing_covers_it() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one")]);
    let first = bench.edit("my-page-a", &[rewrite("x", "two")]);
    let second = bench.edit("my-page-a", &[rewrite("x", "three")]);
    assert_eq!(bench.undo(&first).kept.len(), 1);
    bench.undo(&second);
    assert_eq!(bench.texts("my-page-a"), ["two"]);
    assert_eq!(bench.undo(&first).kept.len(), 0);
    assert_eq!(bench.texts("my-page-a"), ["one"]);
}

#[test]
fn a_page_the_reader_wrote_on_survives_undoing_its_making() {
    let bench = Bench::new();
    let made = bench.done(
        TIDY,
        vec![Step::Make(page("a", None, &[words("x", "one"), words("y", "two")]))],
    );
    bench.edit(
        "my-page-a",
        &[json!({"type": "insert", "block": words("mine", "My thought.")})],
    );
    let undone = bench.undo(&made);
    assert_eq!(bench.texts("my-page-a"), ["My thought."]);
    assert_eq!(undone.kept.first().unwrap().what, "page");
    assert_eq!(undone.removed.len(), 0);
}

#[test]
fn a_deleted_page_comes_back_whole_for_a_month() {
    let bench = Bench::new();
    bench.make("b", &[words("x", "here")]);
    bench.make(
        "a",
        &[
            words("x", "one"),
            json!({"id": "l", "kind": "link", "fields": {"id": "my-page-b"}}),
        ],
    );
    let before = bench.page("my-page-a");
    let deleted = bench.done(HAND, vec![Step::Delete("my-page-a".to_owned())]);
    assert_eq!(deleted.pages_removed, 1);
    assert_eq!(bench.page("my-page-b").linked_from.len(), 0);
    let all = Notebook::pages::<Shelf>(&bench.db, "ann", &Search::default()).unwrap();
    assert_eq!(all.pages.len(), 1);
    bench.wait(MONTH - 2 * 24 * 60 * 60 * 1_000);
    bench.edit("my-page-b", &[rewrite("x", "still here")]);
    bench.undo(&deleted);
    let after = bench.page("my-page-a");
    assert_eq!((after.blocks, after.links), (before.blocks, before.links));
    assert_eq!(bench.page("my-page-b").linked_from.len(), 1);

    let deleted = bench.done(HAND, vec![Step::Delete("my-page-a".to_owned())]);
    bench.wait(MONTH);
    bench.edit("my-page-b", &[rewrite("x", "later")]);
    assert_eq!(
        code(Notebook::undo(&bench.db, "ann", &deleted.id, bench.now())),
        "notebook_change_not_found"
    );
    let left: i64 = bench
        .db
        .query_row(
            "SELECT count(*) FROM notebook_block WHERE page_id='my-page-a'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn a_page_deleted_since_keeps_its_place_in_the_list_of_what_was_left() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one")]);
    let change = bench.edit("my-page-a", &[rewrite("x", "two")]);
    bench.done(HAND, vec![Step::Delete("my-page-a".to_owned())]);
    let undone = bench.undo(&change);
    assert_eq!(undone.removed, ["my-page-a"]);
    assert_eq!(undone.kept.first().unwrap().what, "page");
}

#[test]
fn undoing_a_tidy_never_takes_the_readers_later_words() {
    let bench = Bench::new();
    bench.make("a", &[words("mine", "My words.")]);
    let insert = |id: &str| json!({"type": "insert", "block": words(id, "Agent words.")});
    let tidy = bench.done(TIDY, vec![edit("my-page-a", 1, &[insert("x"), insert("y")], &[])]);
    bench.edit("my-page-a", &[rewrite("x", "Agent words, as I would say them.")]);
    let undone = bench.undo(&tidy);
    assert_eq!(
        bench.texts("my-page-a"),
        ["My words.", "Agent words, as I would say them."]
    );
    assert_eq!(undone.kept.len(), 1);
}

#[test]
fn a_block_put_back_where_another_now_stands_keeps_the_order() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "1"), words("y", "2"), words("z", "3")]);
    let removed = bench.edit("my-page-a", &[json!({"type": "remove", "block": "y"})]);
    bench.edit(
        "my-page-a",
        &[json!({"type": "insert", "block": words("n", "new"), "after": "x"})],
    );
    bench.undo(&removed);
    let texts = bench.texts("my-page-a");
    assert_eq!(
        (texts.first().unwrap().as_str(), texts.last().unwrap().as_str()),
        ("1", "3")
    );
    assert_eq!(texts.len(), 4);
    let sorts: i64 = bench
        .db
        .query_row("SELECT count(DISTINCT sort) FROM notebook_block", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sorts, 4, "every block has a place of its own");
}

#[test]
fn history_lists_changes_newest_first_a_page_at_a_time_and_forgets_the_oldest() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "0")]);
    for turn in 1..=520 {
        bench.edit("my-page-a", &[rewrite("x", &turn.to_string())]);
    }
    let first = Notebook::history(&bench.db, "ann", "my-page-a", None).unwrap();
    assert_eq!((first.changes.len(), first.next), (50, Some(472)));
    assert!(
        first
            .changes
            .windows(2)
            .all(|two| two[0].created_at > two[1].created_at)
    );
    let (mut seen, mut next) = (first.changes.len(), first.next);
    while next.is_some() {
        let more = Notebook::history(&bench.db, "ann", "my-page-a", next).unwrap();
        seen += more.changes.len();
        next = more.next;
    }
    assert_eq!(seen, 500);
}

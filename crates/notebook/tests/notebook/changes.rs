use serde_json::json;
use wordperch_contract::types::{NoteAuthor, NotePageChangeOrigin};
use wordperch_core::language::Language;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Edits, Notebook as _, Outcome, Step};

use crate::bench::{Bench, Shelf, code, edit, page, rewrite, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;
const TIDY: NotePageChangeOrigin = NotePageChangeOrigin::Tidy;
const CHAT: NotePageChangeOrigin = NotePageChangeOrigin::Chat;

#[test]
fn two_changes_to_different_blocks_both_apply() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one"), words("y", "two")]);
    bench.done(HAND, vec![edit("my-page-a", 1, &[rewrite("x", "ONE")], &[])]);
    bench.done(HAND, vec![edit("my-page-a", 1, &[rewrite("y", "TWO")], &[])]);
    let insert = json!({"type": "insert", "block": words("z", "between"), "after": "x"});
    bench.done(HAND, vec![edit("my-page-a", 1, &[insert], &[])]);
    assert_eq!(bench.texts("my-page-a"), ["ONE", "between", "TWO"]);
}

#[test]
fn a_block_edited_since_is_refused_and_comes_back_as_it_is_now() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one"), words("y", "two")]);
    bench.edit(
        "my-page-a",
        &[rewrite("x", "ONE"), json!({"type": "remove", "block": "y"})],
    );
    let conflict = bench.conflict(
        "my-page-a",
        1,
        &[words_after("new", "x"), rewrite("x", "mine"), rewrite("y", "mine")],
    );
    assert_eq!(conflict.code, "notebook_changed");
    assert_eq!(conflict.blocks.len(), 1);
    assert_eq!(conflict.blocks.first().unwrap().text, "ONE");
    assert_eq!(conflict.gone, ["y"]);
    assert_eq!(conflict.page.revision, 2);
    assert_eq!(bench.texts("my-page-a"), ["ONE"], "none of the operations was applied");
}

fn words_after(id: &str, after: &str) -> serde_json::Value {
    json!({"type": "insert", "block": words(id, "new"), "after": after})
}

#[test]
fn a_title_changed_since_is_refused() {
    let bench = Bench::new();
    bench.make("a", &[]);
    bench.edit("my-page-a", &[json!({"type": "title", "title": "Tides"})]);
    let conflict = bench.conflict("my-page-a", 1, &[json!({"type": "title", "title": "Waves"})]);
    assert_eq!(conflict.page.title, "Tides");
    assert!(conflict.blocks.is_empty() && conflict.gone.is_empty());
}

#[test]
fn the_same_operation_twice_changes_nothing_more() {
    let bench = Bench::new();
    let make = Edits::by_hand(
        "make-it-once".to_owned(),
        Step::Make(page("a", None, &[words("x", "one")])),
    );
    let Outcome::Applied(first) = bench.apply(&make).unwrap() else {
        panic!("a conflict");
    };
    bench.edit("my-page-a", &[rewrite("x", "ONE")]);
    let Outcome::Applied(again) = bench.apply(&make).unwrap() else {
        panic!("a conflict");
    };
    assert!(again.repeated && !first.repeated);
    assert_eq!(again.change.id, first.change.id);
    let answer = Notebook::answer(&bench.db, "ann", &again).unwrap();
    assert_eq!((answer.page.revision, answer.page.id.as_str()), (2, "my-page-a"));
    assert_eq!(bench.texts("my-page-a"), ["ONE"]);
    let other = Edits::by_hand("make-it-once".to_owned(), Step::Delete("my-page-a".to_owned()));
    assert_eq!(code(bench.apply(&other)), "operation_reused");
}

#[test]
fn blocks_move_and_stay_in_order() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "1"), words("y", "2"), words("z", "3")]);
    bench.edit("my-page-a", &[json!({"type": "move", "block": "z", "before": "x"})]);
    assert_eq!(bench.texts("my-page-a"), ["3", "1", "2"]);
    bench.edit("my-page-a", &[json!({"type": "move", "block": "z", "after": "x"})]);
    assert_eq!(bench.texts("my-page-a"), ["1", "3", "2"]);
    let change = bench.edit("my-page-a", &[json!({"type": "move", "block": "x"})]);
    assert_eq!(bench.texts("my-page-a"), ["3", "2", "1"]);
    assert_eq!((change.moved, change.changed, change.added), (1, 0, 0));
}

#[test]
fn tidying_leaves_every_word_of_the_reader() {
    let bench = Bench::new();
    bench.make("a", &[words("mine", "I think the keeper lies.")]);
    let insert = json!({"type": "insert", "block": words("agents", "The keeper hides the log."), "after": "mine"});
    bench.done(TIDY, vec![edit("my-page-a", 1, &[insert], &[])]);
    let refused = "notebook_written_by_reader";
    for operation in [
        rewrite("mine", "The keeper lies."),
        json!({"type": "change", "block": "mine", "kind": "list"}),
        json!({"type": "remove", "block": "mine"}),
        json!({"type": "move", "block": "mine", "after": "agents"}),
        json!({"type": "title", "title": "The keeper"}),
        json!({"type": "layout", "layout": "wide"}),
        json!({"type": "kind", "kind": "idea"}),
    ] {
        let steps = vec![edit("my-page-a", 2, std::slice::from_ref(&operation), &[])];
        assert_eq!(code(bench.by(TIDY, steps)), refused, "{operation}");
    }
    assert_eq!(
        code(bench.by(TIDY, vec![Step::Delete("my-page-a".to_owned())])),
        refused
    );
    bench.done(
        TIDY,
        vec![edit("my-page-a", 2, &[rewrite("agents", "The log is missing.")], &[])],
    );
    assert_eq!(
        bench.texts("my-page-a"),
        ["I think the keeper lies.", "The log is missing."]
    );
}

#[test]
fn a_block_the_reader_has_changed_is_theirs_from_then_on() {
    let bench = Bench::new();
    bench.done(
        CHAT,
        vec![Step::Make(page(
            "a",
            None,
            &[words("x", "A draft."), words("y", "Another.")],
        ))],
    );
    assert_eq!(bench.block("my-page-a", "x").author, NoteAuthor::Agent);
    bench.edit("my-page-a", &[rewrite("x", "My draft.")]);
    assert_eq!(bench.block("my-page-a", "x").author, NoteAuthor::Reader);
    bench.done(
        CHAT,
        vec![edit("my-page-a", 2, &[rewrite("x", "My draft, shorter.")], &[])],
    );
    assert_eq!(
        bench.block("my-page-a", "x").author,
        NoteAuthor::Reader,
        "asked for, still theirs"
    );
    let steps = vec![edit("my-page-a", 3, &[rewrite("x", "Tidied.")], &[])];
    assert_eq!(code(bench.by(TIDY, steps)), "notebook_written_by_reader");
    assert_eq!(
        code(bench.by(TIDY, vec![Step::Delete("my-page-a".to_owned())])),
        "notebook_written_by_reader"
    );
}

#[test]
fn what_does_not_fit_is_refused_with_a_plain_code() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one")]);
    let insert = |block: serde_json::Value| json!({"type": "insert", "block": block});
    let long = "a".repeat(20_001);
    for block in [
        json!({"kind": "Paragraph", "text": "a"}),
        json!({"kind": "paragraph", "text": long}),
        json!({"kind": "paragraph", "text": "a", "depth": 9}),
        json!({"kind": "paragraph", "text": "ab", "spans": [{"end": 3}]}),
        json!({"kind": "paragraph", "text": "ab", "spans": [{"end": 2}, {"end": 1}]}),
        json!({"kind": "picture"}),
        json!({"kind": "hologram", "text": " "}),
        json!({"kind": "paragraph", "text": "a", "sources": [{"kind": "note"}]}),
        json!({"kind": "paragraph", "text": "a", "fields": {"big": "b".repeat(70_000)}}),
        json!({"id": "a b", "kind": "paragraph", "text": "a"}),
    ] {
        let steps = vec![edit("my-page-a", 1, &[insert(block.clone())], &[])];
        assert_eq!(code(bench.by(HAND, steps)), "invalid_notebook_block", "{block}");
    }
    let many = vec![rewrite("x", "two"); 201];
    assert_eq!(
        code(bench.by(HAND, vec![edit("my-page-a", 1, &many, &[])])),
        "notebook_too_many_operations"
    );
    for steps in [
        vec![edit("my-page-a", 1, &[], &[])],
        vec![edit("my-page-a", 9, &[rewrite("x", "two")], &[])],
        vec![edit(
            "my-page-a",
            1,
            &[json!({"type": "layout", "layout": "Wide!"})],
            &[],
        )],
        vec![edit(
            "my-page-a",
            1,
            &[json!({"type": "title", "title": "t".repeat(201)})],
            &[],
        )],
        vec![edit("my-page-a", 1, &[json!({"type": "kind", "kind": "book"})], &[])],
        vec![edit("my-page-a", 1, &[json!({"type": "kind", "kind": "poem"})], &[])],
        vec![Step::Make(page("a", None, &[]))],
    ] {
        assert_eq!(code(bench.by(HAND, steps)), "invalid_notebook");
    }
    assert_eq!(
        code(bench.by(HAND, vec![Step::Delete("my-page-none".to_owned())])),
        "notebook_page_not_found"
    );
    assert_eq!(bench.texts("my-page-a"), ["one"]);
}

#[test]
fn a_page_and_a_notebook_have_an_end() {
    let bench = Bench::new();
    bench.make("a", &[]);
    for turn in 0..10 {
        let blocks: Vec<_> = (0..200)
            .map(|n| json!({"type": "insert", "block": words(&format!("b{turn}-{n}"), "word")}))
            .collect();
        bench.edit("my-page-a", &blocks);
    }
    let one_more = vec![edit(
        "my-page-a",
        11,
        &[json!({"type": "insert", "block": words("z", "word")})],
        &[],
    )];
    assert_eq!(code(bench.by(HAND, one_more)), "notebook_page_full");
    bench.edit("my-page-a", &[json!({"type": "remove", "block": "b0-0"})]);
    bench
        .db
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<9999)
             INSERT INTO notebook_page(id, principal_id, kind, author, title, title_by, title_revision, title_change,
                layout, layout_by, layout_change, revision, created_at, updated_at, state_change)
             SELECT 'filler-'||i, 'ann', 'page', 'reader', 'Filler', 'reader', 1, 'c', 'plain', 'reader', 'c', 1, i, i,
                'c' FROM n",
        )
        .unwrap();
    assert_eq!(
        code(bench.by(HAND, vec![Step::Make(page("b", None, &[]))])),
        "notebook_full"
    );
}

#[test]
fn one_change_can_touch_several_pages_or_none() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "one")]);
    bench.make("b", &[words("x", "one")]);
    bench.edit("my-page-b", &[rewrite("x", "ONE")]);
    let steps = vec![
        edit("my-page-a", 1, &[rewrite("x", "two")], &[]),
        edit("my-page-b", 1, &[rewrite("x", "two")], &[]),
    ];
    let Outcome::Conflict(conflict) = bench.by(CHAT, steps).unwrap() else {
        panic!("applied");
    };
    assert_eq!(conflict.page.id, "my-page-b");
    assert_eq!(
        bench.texts("my-page-a"),
        ["one"],
        "the first page waited for the second"
    );
    let change = bench.done(
        CHAT,
        vec![
            edit("my-page-a", 1, &[rewrite("x", "two")], &[]),
            edit("my-page-b", 2, &[rewrite("x", "two")], &[]),
            Step::Make(page("c", None, &[words("x", "three")])),
        ],
    );
    let pages: Vec<&str> = change.pages.iter().map(|page| page.page.as_str()).collect();
    assert_eq!(pages, ["my-page-a", "my-page-b", "my-page-c"]);
    assert_eq!((change.changed, change.added, change.pages_added), (2, 1, 1));
    let history = Notebook::history(&bench.db, "ann", "my-page-b", None).unwrap();
    assert_eq!(
        history.changes.first().unwrap().pages.first().unwrap().page,
        "my-page-b"
    );
}

#[test]
fn a_block_of_an_unknown_kind_keeps_its_words_and_fields() {
    let bench = Bench::new();
    let block = json!({"id": "x", "kind": "hologram", "text": "A turning lamp.", "fields": {"spin": 3, "none": null}});
    bench.make("a", &[block]);
    let kept = bench.block("my-page-a", "x");
    assert_eq!(
        (kept.kind.as_str(), kept.text.as_str()),
        ("hologram", "A turning lamp.")
    );
    assert_eq!(json!(kept.fields), json!({"spin": 3}));
    let markdown = Notebook::markdown::<Shelf>(&bench.db, "ann", "my-page-a", Language::English).unwrap();
    assert_eq!(markdown.text, "# Page a\n\nA turning lamp.\n");
}

#[test]
fn a_table_is_found_by_the_words_in_its_cells() {
    let bench = Bench::new();
    bench.make(
        "a",
        &[json!({"id": "x", "kind": "table", "fields": {"cells": [["Lamp", "Oil"], ["Old", "Whale"]]}})],
    );
    assert_eq!(bench.block("my-page-a", "x").text, "Lamp | Oil\nOld | Whale");
}

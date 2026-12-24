use serde_json::{Value, json};
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Restored, Step};

use crate::bench::{Bench, START, Shelf, code, edit, page, rewrite, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;

fn written(bench: &Bench) -> Value {
    bench.make("b", &[words("x", "There.")]);
    bench.done(
        HAND,
        vec![Step::Make(page(
            "a",
            Some("tide"),
            &[
                words("x", "One."),
                json!({"id": "l", "kind": "link", "fields": {"id": "my-page-b"}}),
                json!({"id": "s", "kind": "paragraph", "text": "See Page b", "spans": [
                    {"end": 4}, {"end": 10, "marks": {"href": "wordperch:page/my-page-b"}}]}),
            ],
        ))],
    );
    bench.edit(
        "my-page-a",
        &[rewrite("x", "Two."), json!({"type": "remove", "block": "s"})],
    );
    bench.undo(&bench.edit("my-page-a", &[rewrite("x", "Three.")]));
    Notebook::export::<Shelf>(&bench.db, "ann", None).unwrap()
}

#[test]
fn an_export_brings_pages_links_and_history_to_another_server() {
    let old = Bench::new();
    let exported = written(&old);
    let new = Bench::new();
    let restored = Notebook::restore(&new.db, "ann", &exported).unwrap();
    assert_eq!(
        restored,
        Restored {
            added: 2,
            already_here: 0
        }
    );
    assert_eq!(new.page("my-page-a"), old.page("my-page-a"));
    assert_eq!(new.page("my-page-b"), old.page("my-page-b"));
    let history = |bench: &Bench| Notebook::history(&bench.db, "ann", "my-page-a", None).unwrap();
    assert_eq!(history(&new), history(&old));
    assert_eq!(Notebook::export::<Shelf>(&new.db, "ann", None).unwrap(), exported);
    let edit = history(&new)
        .changes
        .into_iter()
        .find(|change| change.removed == 1)
        .unwrap();
    new.undo(&edit);
    assert_eq!(new.texts("my-page-a"), ["One.", "", "See Page b"]);
    let again = Notebook::restore(&new.db, "ann", &exported).unwrap();
    assert_eq!(
        again,
        Restored {
            added: 0,
            already_here: 2
        }
    );
    assert_eq!(
        new.texts("my-page-a"),
        ["One.", "", "See Page b"],
        "what is here already stays as it is"
    );
}

#[test]
fn a_second_account_on_the_same_server_gets_copies_that_link_to_each_other() {
    let bench = Bench::new();
    let exported = written(&bench);
    let restored = Notebook::restore(&bench.db, "bob", &exported).unwrap();
    assert_eq!(restored.added, 2);
    let theirs = Notebook::pages::<Shelf>(&bench.db, "bob", &wordperch_notebook_api::Search::default()).unwrap();
    assert!(
        theirs
            .pages
            .iter()
            .all(|page| page.id != "my-page-a" && page.id != "my-page-b")
    );
    let copy = theirs.pages.iter().find(|page| page.title == "Page a").unwrap();
    let linked = Notebook::page(&bench.db, "bob", &copy.id).unwrap();
    let target = &linked.links.first().unwrap().page;
    assert!(theirs.pages.iter().any(|page| page.id == *target));
    let history = Notebook::history(&bench.db, "bob", &copy.id, None).unwrap();
    let edit = history.changes.iter().find(|change| change.removed == 1).unwrap();
    Notebook::undo(&bench.db, "bob", &edit.id, START).unwrap();
    assert_eq!(
        bench.texts("my-page-a"),
        ["Two.", ""],
        "the first account's page is untouched"
    );
}

#[test]
fn a_damaged_export_is_refused() {
    let bench = Bench::new();
    let exported = written(&bench);
    let new = Bench::new();
    for (path, value) in [
        ("/pages/0/kind", json!("scroll")),
        ("/pages/0/blocks/0/kind", json!("Big")),
        ("/pages/0/blocks/0/sort", json!("a0")),
        ("/pages/0/blocks/0/id", json!("l")),
        ("/pages/0/blocks", json!(3)),
    ] {
        let mut damaged = exported.clone();
        *damaged.pointer_mut(path).unwrap() = value;
        assert_eq!(
            code(Notebook::restore(&new.db, "ann", &damaged)),
            "invalid_archive",
            "{path}"
        );
    }
}

#[test]
fn one_books_export_has_only_its_pages() {
    let bench = Bench::new();
    written(&bench);
    bench.done(
        HAND,
        vec![
            edit("my-page-b", 1, &[rewrite("x", "Both.")], &[]),
            edit("my-page-a", 4, &[rewrite("x", "Both.")], &[]),
        ],
    );
    let exported = Notebook::export::<Shelf>(&bench.db, "ann", Some("tide")).unwrap();
    assert_eq!(exported["pages"].as_array().unwrap().len(), 1);
    let touched = exported["changes"].as_array().unwrap();
    assert!(
        touched
            .iter()
            .all(|change| change["pages"].as_array().unwrap().len() == 1)
    );
    assert_eq!(touched.len(), 4);
}

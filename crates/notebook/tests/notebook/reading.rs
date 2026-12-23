use std::time::Instant;

use serde_json::json;
use wordperch_contract::types::NotePageChangeOrigin;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Search, Step};

use crate::bench::{Bench, Shelf, code, page, rewrite, words};

const HAND: NotePageChangeOrigin = NotePageChangeOrigin::Reader;

fn search(q: &str) -> Search {
    Search {
        q: Some(q.to_owned()),
        ..Search::default()
    }
}

fn found(bench: &Bench, search: &Search) -> Vec<String> {
    let found = Notebook::pages::<Shelf>(&bench.db, "ann", search).unwrap();
    found.pages.into_iter().map(|page| page.id).collect()
}

#[test]
fn search_finds_words_in_titles_and_blocks_and_follows_every_change() {
    let bench = Bench::new();
    bench.make("a", &[words("x", "First line.\nThe Keeper of the lamp.")]);
    bench.make("b", &[words("x", "Nothing here.")]);
    let hit = Notebook::pages::<Shelf>(&bench.db, "ann", &search("keeper LAMP")).unwrap();
    assert_eq!(hit.pages.len(), 1);
    assert_eq!(
        hit.pages.first().unwrap().found.as_deref(),
        Some("The Keeper of the lamp.")
    );
    assert_eq!(found(&bench, &search("page b")), ["my-page-b"]);
    assert_eq!(
        found(&bench, &search("of")),
        ["my-page-a"],
        "two letters are searched as well"
    );
    assert!(found(&bench, &search("100%")).is_empty() && found(&bench, &search("\"")).is_empty());
    let change = bench.edit("my-page-a", &[rewrite("x", "An owl.")]);
    assert_eq!(found(&bench, &search("keeper")).len(), 0);
    bench.undo(&change);
    assert_eq!(found(&bench, &search("keeper")), ["my-page-a"]);
    bench.done(HAND, vec![Step::Delete("my-page-a".to_owned())]);
    assert_eq!(found(&bench, &search("keeper")).len(), 0);
}

#[test]
fn pages_are_listed_by_book_and_kind_a_page_at_a_time() {
    let bench = Bench::new();
    for n in 0..130 {
        let mut new = page(
            &format!("{n:03}"),
            (n % 2 == 0).then_some("tide"),
            &[words("x", "One.")],
        );
        new.kind = Some(if n % 5 == 0 { "idea" } else { "page" }.to_owned());
        bench.done(HAND, vec![Step::Make(new)]);
    }
    let (mut seen, mut before) = (Vec::new(), None);
    loop {
        let search = Search {
            before,
            ..Search::default()
        };
        let list = Notebook::pages::<Shelf>(&bench.db, "ann", &search).unwrap();
        assert!(list.pages.len() <= 60);
        seen.extend(list.pages.into_iter().map(|page| page.id));
        before = list.next;
        if before.is_none() {
            break;
        }
    }
    assert_eq!(seen.len(), 130);
    assert!(seen.windows(2).all(|two| two[0] > two[1]), "newest first");
    let ideas = Search {
        book: Some("tide".to_owned()),
        kind: Some("idea".to_owned()),
        ..Search::default()
    };
    assert_eq!(found(&bench, &ideas).len(), 13);
    let wrong = |search: &Search| code(Notebook::pages::<Shelf>(&bench.db, "ann", search));
    assert_eq!(
        wrong(&Search {
            kind: Some("scroll".to_owned()),
            ..Search::default()
        }),
        "invalid_notebook"
    );
    assert_eq!(
        wrong(&Search {
            before: Some("soon".to_owned()),
            ..Search::default()
        }),
        "invalid_notebook"
    );
}

#[test]
fn a_page_lists_what_it_links_to_and_what_links_to_it() {
    let bench = Bench::new();
    let link = |id: &str, page: &str| json!({"id": id, "kind": "link", "text": "over there", "fields": {"id": page}});
    bench.make(
        "a",
        &[
            link("one", "my-page-b"),
            link("self", "my-page-a"),
            link("ahead", "my-page-z"),
        ],
    );
    bench.make(
        "b",
        &[json!({"id": "s", "kind": "paragraph", "text": "back",
        "spans": [{"end": 4, "marks": {"href": "wordperch:page/my-page-a"}}]})],
    );
    let page_a = bench.page("my-page-a");
    assert_eq!(page_a.links.len(), 1);
    assert_eq!(
        (page_a.links[0].page.as_str(), page_a.links[0].title.as_str()),
        ("my-page-b", "Page b")
    );
    assert_eq!(
        (
            page_a.linked_from[0].page.as_str(),
            page_a.linked_from[0].block.as_str()
        ),
        ("my-page-b", "s")
    );
    bench.edit("my-page-b", &[json!({"type": "title", "title": "Renamed"})]);
    assert_eq!(bench.page("my-page-a").links[0].title, "Renamed");
    bench.make("z", &[]);
    assert_eq!(
        bench.page("my-page-a").links.len(),
        2,
        "a page made later is linked at once"
    );
    Notebook::apply::<Shelf>(
        &bench.db,
        "bob",
        &wordperch_notebook_api::Edits::by_hand(
            "bobs-my-page-1".to_owned(),
            Step::Make(page("bob", None, &[link("spy", "my-page-a")])),
        ),
        bench.now(),
    )
    .unwrap();
    assert_eq!(bench.page("my-page-a").linked_from.len(), 1);
    let bobs = Notebook::page(&bench.db, "bob", "my-page-bob").unwrap();
    assert_eq!(
        bobs.links.len(),
        0,
        "a guessed id shows nothing of another reader's page"
    );
}

#[test]
fn deleting_an_account_deletes_its_pages_and_nobody_elses() {
    let bench = Bench::new();
    bench.make(
        "a",
        &[json!({"kind": "link", "text": "one", "fields": {"id": "my-page-b"}, "sources": [{"kind": "note", "id": "n"}]})],
    );
    Notebook::apply::<Shelf>(
        &bench.db,
        "bob",
        &wordperch_notebook_api::Edits::by_hand(
            "bobs-my-page-1".to_owned(),
            Step::Make(page("bob", None, &[words("x", "Bob.")])),
        ),
        bench.now(),
    )
    .unwrap();
    bench
        .db
        .execute("DELETE FROM library_reader WHERE id='ann'", [])
        .unwrap();
    for (table, left) in [
        ("notebook_page", 1),
        ("notebook_block", 1),
        ("notebook_link", 0),
        ("notebook_source", 0),
        ("notebook_change", 1),
        ("notebook_change_page", 1),
    ] {
        let count: i64 = bench
            .db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, left, "{table}");
    }
    assert!(Notebook::page(&bench.db, "bob", "my-page-bob").is_ok());
}

#[test]
fn a_page_of_five_hundred_blocks_opens_and_changes_quickly() {
    let bench = Bench::new();
    let blocks: Vec<_> = (0..500)
        .map(|n| {
            words(
                &format!("b{n}"),
                &format!("Block {n}: {}", "the lamp turns over the sea ".repeat(8)),
            )
        })
        .collect();
    bench.make("a", &blocks);
    for n in 0..300 {
        bench.make(&format!("other-{n}"), &[words("x", "The lamp again.")]);
    }
    let timed = |what: &str, most: u128, work: &dyn Fn()| {
        let started = Instant::now();
        for _ in 0..10 {
            work();
        }
        let each = started.elapsed().as_millis() / 10;
        assert!(each < most, "{what} took {each} ms");
    };
    timed("opening", 60, &|| assert_eq!(bench.page("my-page-a").blocks.len(), 500));
    timed("changing", 120, &|| {
        bench.edit("my-page-a", &[rewrite("b250", "Changed.")]);
    });
    timed("listing", 60, &|| {
        assert_eq!(found(&bench, &Search::default()).len(), 60);
    });
    timed("searching", 250, &|| {
        assert_eq!(found(&bench, &search("lamp")).len(), 60);
    });
}

#[test]
fn lists_and_pages_are_read_through_an_index() {
    let bench = Bench::new();
    let plan = |sql: &str| -> String {
        let mut statement = bench.db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let rows = statement.query_map([], |r| r.get::<_, String>(3)).unwrap();
        rows.map(|row| row.unwrap()).collect::<Vec<_>>().join("\n")
    };
    let recent = plan(
        "SELECT id FROM notebook_page p WHERE p.principal_id='ann' AND p.deleted_at IS NULL
            AND (p.updated_at, p.id)<(9, 'z') ORDER BY p.updated_at DESC, p.id DESC LIMIT 61",
    );
    assert!(
        recent.contains("notebook_page_recent") && !recent.contains("TEMP B-TREE"),
        "{recent}"
    );
    let blocks = plan("SELECT text FROM notebook_block WHERE page_id='a' ORDER BY sort, id");
    assert!(
        blocks.contains("notebook_block_order") && !blocks.contains("TEMP B-TREE"),
        "{blocks}"
    );
    let history =
        plan("SELECT change_id FROM notebook_change_page WHERE page_id='a' AND revision<9 ORDER BY revision DESC");
    assert!(
        history.contains("notebook_change_page_history") && !history.contains("TEMP B-TREE"),
        "{history}"
    );
}

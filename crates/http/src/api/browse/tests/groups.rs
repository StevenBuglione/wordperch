use serde_json::{Value, json};

use wordperch_library_api::catalog::query::{QueryCalls as _, Scope, View};
use wordperch_library_api::cover_checks::{CoverChecks as _, CoverState};
use wordperch_store::Error;
use wordperch_testkit::library::data::SECTIONS;

use super::linked::LIBRARY;
use super::stocked::{PLAIN, Stocked, Volume, one};
use crate::{Services, Tested};

const HARBOUR: (i64, &str) = (10, "Harbour");
const OWEN: &[(i64, &str)] = &[(8, "Owen Beck")];

fn volume(id: &'static str, number: f64) -> Volume<'static> {
    Volume {
        id,
        series: HARBOUR,
        number: Some(number),
        ..PLAIN
    }
}

async fn harbour() -> Stocked {
    Stocked::with(&[
        volume("one", 1.0),
        volume("two", 2.0),
        volume("four", 4.0),
        volume("five", 5.0),
        Volume {
            id: "alone",
            series: (20, "alone"),
            ..PLAIN
        },
        Volume {
            id: "elsewhere",
            series: (30, "elsewhere"),
            writers: OWEN,
            section: 1,
            ..PLAIN
        },
    ])
    .await
}

fn ids(group: &Value) -> Vec<&str> {
    let covers = group["covers"].as_array().into_iter().flatten();
    covers.map(|cover| cover["id"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn covers_start_with_the_book_being_read_and_the_next_one() {
    let stocked = harbour().await;
    let series = async || stocked.get("series?covers=3").await["series"].clone();
    let new = series().await;
    assert_eq!(ids(one(&new, "@north/10")), ["one", "two", "four"]);
    stocked.finish(&stocked.ada, "one", 5);
    assert_eq!(ids(one(&series().await, "@north/10")), ["two", "one", "four"]);
    stocked.read_elsewhere("four", 41, "2026-05-01T00:00:00");
    let reading = series().await;
    let harbour = one(&reading, "@north/10");
    assert_eq!(ids(harbour), ["four", "five", "one"]);
    assert_eq!(
        harbour["covers"][0],
        json!({"id": "four", "title": "four", "author": "Mae Linden", "status": "reading", "progressPercent": 41})
    );
    assert_eq!(
        harbour["covers"][1],
        json!({"id": "five", "title": "five", "author": "Mae Linden", "status": "unread"})
    );
    stocked.finish(&stocked.ada, "five", 5);
    assert_eq!(ids(one(&series().await, "@north/10")), ["four", "two", "one"]);
    for book in ["two", "four"] {
        stocked.finish(&stocked.ada, book, 5);
    }
    assert_eq!(ids(one(&series().await, "@north/10")), ["one", "two", "four"]);
}

#[tokio::test]
async fn authors_and_search_show_covers_only_when_asked() {
    let stocked = harbour().await;
    let authors = stocked.get("authors?covers=2").await["authors"].clone();
    assert_eq!(ids(one(&authors, "@north/7")), ["one", "two"]);
    assert_eq!(ids(one(&authors, "@north/8")), ["elsewhere"]);
    let found = stocked.get("search?query=harbour&covers=1").await;
    assert_eq!(ids(one(&found["series"], "@north/10")), ["one"]);
    let found = stocked.get("search?query=linden&covers=3").await;
    assert_eq!(ids(one(&found["authors"], "@north/7")), ["one", "two", "four"]);
    for (path, list) in [
        ("series", "series"),
        ("authors", "authors"),
        ("search?query=harbour", "series"),
        ("me/shelves", "mine"),
    ] {
        for group in stocked.get(path).await[list].as_array().unwrap() {
            assert!(group.get("covers").is_none(), "{path} gives covers");
            assert!(group.get("missing").is_none(), "{path} gives missing numbers");
        }
    }
    for path in ["series", "authors", "search?query=a", "me/shelves"] {
        for covers in ["0", "4", "", "three"] {
            let path = format!("{path}{}covers={covers}", if path.contains('?') { '&' } else { '?' });
            assert_eq!(
                stocked.refused(&path).await,
                (422, json!("invalid_catalog_query")),
                "{path}"
            );
        }
    }
}

#[tokio::test]
async fn a_series_says_which_volumes_are_missing_unless_the_reader_hides_them() {
    let stocked = harbour().await;
    let missing = async || one(&stocked.get("series?covers=3").await["series"], "@north/10")["missing"].clone();
    assert_eq!(missing().await, json!([3]));
    stocked.run("UPDATE catalog_series SET total_count=7 WHERE upstream_id=10", []);
    assert_eq!(missing().await, json!([3, 6, 7]));
    stocked.run(
        "INSERT INTO reader_preference VALUES(?,'library.missingVolumes','hide',1)",
        [&stocked.ada],
    );
    assert_eq!(missing().await, Value::Null);
}

#[tokio::test]
async fn no_cover_comes_from_a_section_the_reader_may_not_open() {
    let stocked = harbour().await;
    stocked.linked.allow_only("@north/1");
    let authors = stocked.get("authors?covers=3").await["authors"].clone();
    assert_eq!(authors.as_array().unwrap().len(), 1, "{authors}");
    stocked.shelve("shelf-mixed", "manual", &["elsewhere", "two"]);
    stocked.shelve("shelf-hidden", "manual", &["elsewhere"]);
    let shelves = stocked.get("me/shelves?covers=3").await["mine"].clone();
    assert_eq!(ids(one(&shelves, "shelf-mixed")), ["two"]);
    assert!(one(&shelves, "shelf-hidden").get("covers").is_none(), "{shelves}");
}

#[tokio::test]
async fn a_collection_keeps_its_own_order_and_a_smart_shelf_its_rules() {
    let stocked = harbour().await;
    stocked.shelve("shelf-evening", "manual", &["five", "alone", "one"]);
    stocked.shelve("shelf-by-title", "title", &["five", "alone", "one"]);
    stocked.run(
        "INSERT INTO reader_shelf(id,principal_id,kind,name,rules,sort,position,created_at,updated_at)
         VALUES('shelf-rest',?,'smart','rest','{\"states\":[\"finished\"]}','title',9,1,1)",
        [&stocked.ada],
    );
    stocked.finish(&stocked.ada, "two", 5);
    let shelves = stocked.get("me/shelves?covers=2").await["mine"].clone();
    assert_eq!(ids(one(&shelves, "shelf-evening")), ["five", "alone"]);
    assert_eq!(ids(one(&shelves, "shelf-by-title")), ["alone", "five"]);
    assert_eq!(ids(one(&shelves, "shelf-rest")), ["two"]);
}

#[tokio::test]
async fn a_book_with_two_copies_is_told_by_the_preferred_one() {
    type Lists = <Tested as Services>::LibraryCatalogQuery;
    type Checks = <Tested as Services>::LibraryCoverChecks;
    let volumes = [
        ("birch", 1, &[(1, "Mae Linden")][..]),
        ("a-birch", 2, &[(2, "Owen Beck"), (3, "Ada Wren")]),
        ("cedar", 3, &[(1, "Mae Linden"), (3, "Ada Wren")]),
        ("a-cedar", 4, &[]),
        ("maple", 5, &[(3, "Ada Wren")]),
    ]
    .map(|(id, series, writers)| Volume {
        id,
        series: (series, id),
        writers,
        ..PLAIN
    });
    let stocked = Stocked::with(&volumes).await;
    stocked.run(
        "UPDATE catalog_writer SET position=1-position WHERE upstream_series=2",
        [],
    );
    for (copy, book) in [("a-birch", "birch"), ("a-cedar", "cedar")] {
        stocked.run("UPDATE catalog_book SET book_id=? WHERE copy_id=?", [book, copy]);
    }
    let view = View {
        sources: vec![Scope {
            connection: LIBRARY.into(),
            sections: SECTIONS.iter().map(|section| section.id.to_string()).collect(),
            age: None,
            listed: None,
        }],
    };
    let store = stocked.linked.house.server.store().unwrap();
    let asked = ["maple", "birch", "cedar", "unknown"];
    let writers = store
        .read(|db| Ok::<_, Error>(Lists::view_writers(&view, db, &asked)?))
        .unwrap();
    let names = |book: &str| -> Vec<&str> { writers[book].iter().map(|(_, name)| name.as_str()).collect() };
    assert_eq!(names("birch"), ["Ada Wren", "Owen Beck"]);
    assert_eq!(names("cedar"), ["Mae Linden", "Ada Wren"]);
    assert_eq!(names("maple"), ["Ada Wren"]);
    assert_eq!(writers.len(), 3);

    for (copy, verdict) in [
        ("birch", "none"),
        ("a-birch", "cover"),
        ("cedar", "none"),
        ("a-cedar", "blank"),
    ] {
        stocked.run(
            "INSERT INTO cover_check(copy_id,verdict,digest,rules,library_changed_at,checked_at)
             VALUES(?1,?2,CASE WHEN ?2<>'none' THEN x'01' END,1,'',1)",
            [copy, verdict],
        );
    }
    let states = store
        .read(|db| Ok::<_, Error>(Checks::cover_states(db, &stocked.ada, &asked)?))
        .unwrap();
    assert_eq!(
        states.into_iter().collect::<Vec<_>>(),
        [("cedar".to_owned(), CoverState::Replaced)]
    );
}

#[tokio::test]
async fn home_names_the_writers_of_a_copy_the_reader_may_open() {
    let stocked = Stocked::with(&[
        Volume {
            id: "birch",
            series: (1, "Birch"),
            ..PLAIN
        },
        Volume {
            id: "a-birch",
            series: (2, "Birch"),
            writers: OWEN,
            section: 1,
            ..PLAIN
        },
    ])
    .await;
    stocked.run("UPDATE catalog_book SET book_id='birch'", []);
    let writers = async || {
        let home = stocked.get("home").await;
        one(&home["books"], "birch")["authors"][0]["name"].clone()
    };
    assert_eq!(writers().await, "Owen Beck", "the preferred copy");
    stocked.linked.allow_only("@north/1");
    assert_eq!(writers().await, "Mae Linden", "the copy in the other section is hidden");
}

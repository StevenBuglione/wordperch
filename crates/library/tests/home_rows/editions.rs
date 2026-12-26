use std::collections::BTreeSet;

use rusqlite::Connection;
use wordperch_library::home::editions::{self, Edition, Row, Settings};
use wordperch_store::{Error, migrations};

use super::day;

const SEED: &str = "
INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation');
INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'https://library.invalid');
INSERT INTO library_active_source VALUES(1, 'c1');
";
const OCTOBER: &str = "2026-10-25";

fn add(db: &Connection, id: &str, genres: &[&str]) {
    db.execute("INSERT INTO library_series(id) VALUES(?1)", [id]).unwrap();
    db.execute(
        "INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
         VALUES(?1, ?1, 'c1', ?1, '1', 'origin', 0)",
        [id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen)
         VALUES('c1', ?1, '1', ?1, ?1, '2026-01-01', '2026-01-01', 1)",
        [id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title, sort_title, genres, added_at)
         VALUES('c1', ?1, '1', ?1, ?1, 0, ?1, ?1, ?2, '2026-01-01')",
        [id, &serde_json::to_string(genres).unwrap()],
    )
    .unwrap();
}

fn library() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    for n in 1..=20 {
        add(&db, &format!("h{n}"), &["Horror"]);
    }
    for n in 1..=5 {
        add(&db, &format!("m{n}"), &["Horror", "Mystery"]);
    }
    for n in 1..=4 {
        add(&db, &format!("n{n}"), &["Snow Stories"]);
    }
    for n in 1..=2 {
        add(&db, &format!("a{n}"), &["Autumn Tales"]);
    }
    add(&db, "x1", &["Fallout Survival"]);
    db
}

fn on(db: &Connection, date: &str) -> Edition {
    editions::for_day(db, "c1", day(date), 0).unwrap()
}

fn row<'a>(edition: &'a Edition, theme: &str) -> Option<&'a Row> {
    edition.rows.iter().find(|row| row.theme == theme)
}

fn set(books: &[String]) -> BTreeSet<&String> {
    books.iter().collect()
}

#[test]
fn a_season_shows_only_with_three_of_the_librarys_own_books_and_only_in_season() {
    let db = library();
    let october = on(&db, OCTOBER);
    let halloween = row(&october, "halloween").unwrap();
    assert_eq!(halloween.books.len(), 25);
    assert!(halloween.lead);
    assert_eq!(halloween.why, "Halloween is on October 31");
    assert!(row(&october, "autumn").is_none(), "two autumn books are no row");
    assert_eq!(on(&db, OCTOBER), october, "the day keeps its edition");

    let november = on(&db, "2026-11-01");
    assert!(row(&november, "halloween").is_none(), "gone the day after");
    let december = on(&db, "2026-12-02");
    let winter: Vec<String> = ["n1", "n2", "n3", "n4"].map(str::to_owned).into();
    assert_eq!(set(&row(&december, "winter").unwrap().books), set(&winter));
    db.execute("UPDATE catalog_book SET genres='[]'", []).unwrap();
    assert_eq!(on(&db, "2026-12-03").rows, [], "nothing is invented");
}

#[test]
fn a_long_season_brings_the_books_not_shown_lately_first() {
    let db = library();
    let books = |date| row(&on(&db, date), "halloween").unwrap().books.clone();
    let (first, second) = (books(OCTOBER), books("2026-10-26"));
    let (shown, waiting) = first.split_at(12);
    let (fresh, again) = second.split_at(waiting.len());
    assert_eq!(set(fresh), set(waiting));
    assert_eq!(set(again), set(shown));

    let rule = |db: &Connection| editions::rules(db, "c1", day("2026-10-20"), &Settings::default()).unwrap();
    let (rested, never_shown) = (library(), library());
    on(&rested, "2026-10-05");
    assert_eq!(rule(&rested), rule(&never_shown), "after 14 days a book is fresh again");
    on(&rested, "2026-10-06");
    assert_ne!(rule(&rested), rule(&never_shown), "on the fourteenth it still waits");
}

#[test]
fn a_theme_turned_off_goes_and_a_pinned_one_comes_first() {
    let db = library();
    editions::save_settings(
        &db,
        &Settings {
            off: vec!["halloween".into()],
            pinned: Some("winter".into()),
            ..Settings::default()
        },
    )
    .unwrap();
    let club = ["Mystery".to_owned()];
    let (from, to) = (day("2026-10-24"), day("2026-10-26"));
    editions::add_date(&db, day(OCTOBER), ("Mystery club", from, to, &club), 0).unwrap();
    let edition = on(&db, OCTOBER);
    let titles: Vec<(&str, bool, bool)> = edition
        .rows
        .iter()
        .map(|row| (row.title.as_str(), row.pinned, row.lead))
        .collect();
    assert_eq!(
        titles,
        [("For winter evenings", true, false), ("Mystery club", false, true)]
    );
    assert!(matches!(
        editions::add_date(&db, day(OCTOBER), ("Backwards", to, from, &club), 0),
        Err(Error::Failure("invalid_home_date"))
    ));
}

#[test]
fn a_frozen_edition_stays_until_the_owner_lets_it_go() {
    let db = library();
    let kept = on(&db, OCTOBER);
    let frozen = Settings {
        frozen: Some(kept.day.clone()),
        ..Settings::default()
    };
    editions::save_settings(&db, &frozen).unwrap();
    editions::forget(&db, day(OCTOBER), day(OCTOBER), None).unwrap();
    assert_eq!(on(&db, "2026-11-03"), kept);
    editions::save_settings(&db, &Settings::default()).unwrap();
    assert!(row(&on(&db, "2026-11-03"), "halloween").is_none());
}

use std::collections::BTreeSet;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_library::home::calendar::DateDraft;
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

fn draft<'a>(title: &'a str, (starts, ends): (&str, &str), words: Option<&'a [String]>, yearly: bool) -> DateDraft<'a> {
    DateDraft {
        title,
        starts: day(starts),
        ends: day(ends),
        words,
        yearly,
    }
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
    let (from, to) = ("2026-10-24", "2026-10-26");
    let meeting = draft("Mystery club", (from, to), Some(&club), false);
    editions::add_date(&db, day(OCTOBER), meeting, 0).unwrap();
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
        editions::add_date(&db, day(OCTOBER), draft("Backwards", (to, from), Some(&club), false), 0),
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

#[test]
fn a_date_saved_before_yearly_dates_still_leads_home() {
    let db = Connection::open_in_memory().unwrap();
    let saved =
        "INSERT INTO home_date VALUES('date-0000abcd', 'Mystery club', '2026-10-24', '2026-10-26', '[\"mystery\"]', 0)";
    for migration in migrations() {
        if migration.sql.contains("ALTER TABLE home_date ADD COLUMN yearly") {
            db.execute_batch(saved).unwrap();
        }
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    for n in 1..=5 {
        add(&db, &format!("m{n}"), &["Mystery"]);
    }
    let edition = on(&db, OCTOBER);
    let club = row(&edition, "date-0000abcd").unwrap();
    assert!(club.lead);
    assert_eq!(
        (club.title.as_str(), club.why.as_str(), club.books.len()),
        ("Mystery club", "Until October 26", 5)
    );
    assert!(
        row(&on(&db, "2027-10-25"), "date-0000abcd").is_none(),
        "it was for once"
    );
}

#[test]
fn a_date_with_only_a_name_shows_books_that_fit_the_name_or_any_books() {
    let db = library();
    let once = ("2026-10-25", "2026-10-25");
    let today = day(OCTOBER);
    let club = editions::add_date(&db, today, draft("Mystery club", once, None, false), 0).unwrap();
    let birthday = editions::add_date(&db, today, draft("Ada's birthday", once, None, true), 0).unwrap();
    let edition = on(&db, OCTOBER);
    let mysteries: Vec<String> = (1..=5).map(|n| format!("m{n}")).collect();
    assert_eq!(set(&row(&edition, &club.id).unwrap().books), set(&mysteries));
    assert_eq!(row(&edition, &birthday.id).unwrap().books.len(), 32);
    let next = on(&db, "2027-10-25");
    assert!(row(&next, &birthday.id).is_some() && row(&next, &club.id).is_none());
}

#[test]
fn a_changed_date_moves_keeps_its_words_and_shows_again() {
    let db = library();
    let words = ["Mystery".to_owned()];
    let (today, first, second) = (day(OCTOBER), ("2026-10-25", "2026-10-25"), ("2026-10-26", "2026-10-26"));
    let date = editions::add_date(&db, today, draft("Mystery club", first, Some(&words), false), 0).unwrap();
    on(&db, "2026-10-26");
    let off = Settings {
        off: vec![date.id.clone()],
        ..Settings::default()
    };
    editions::save_settings(&db, &off).unwrap();
    editions::change_date(&db, today, &date.id, draft("Crime club", second, None, true)).unwrap();
    assert!(row(&on(&db, OCTOBER), &date.id).is_none());
    let edition = on(&db, "2026-10-26");
    let moved = row(&edition, &date.id).unwrap();
    assert_eq!((moved.title.as_str(), moved.books.len()), ("Crime club", 5));
    assert!(matches!(
        editions::change_date(&db, today, "date-ffffffff", draft("Crime club", second, None, true)),
        Err(Error::Failure("home_date_not_found"))
    ));
}

#[test]
fn holidays_can_be_turned_off_and_the_seasons_stay() {
    let db = library();
    let holidays = |holidays, pinned: Option<&str>| {
        let settings = Settings {
            holidays,
            pinned: pinned.map(Into::into),
            ..Settings::default()
        };
        editions::rules(&db, "c1", day("2026-12-31"), &settings).unwrap()
    };
    db.execute(
        "UPDATE catalog_book SET genres='[\"Motivation\"]' WHERE copy_id LIKE 'm%'",
        [],
    )
    .unwrap();
    let themes = |edition: &Edition| edition.rows.iter().map(|r| r.theme.clone()).collect::<Vec<_>>();
    assert_eq!(themes(&holidays(true, None)), ["new-year", "winter"]);
    assert_eq!(themes(&holidays(false, None)), ["winter"]);
    assert_eq!(themes(&holidays(false, Some("halloween"))), ["winter"]);
    let saved: Settings = serde_json::from_str(r#"{"ai":true,"off":["summer"]}"#).unwrap();
    assert!(saved.holidays, "a server that never chose keeps them");
}

#[test]
fn a_kept_home_is_said_in_the_language_of_whoever_asks() {
    let db = library();
    let words = ["horror".to_owned()];
    let today = day(OCTOBER);
    let party = draft("Ada's party", ("2026-10-24", "2026-10-26"), Some(&words), false);
    editions::add_date(&db, today, party, 0).unwrap();
    let kept = on(&db, OCTOBER);
    let said = |language| editions::said(&db, on(&db, OCTOBER), language).unwrap();
    assert_eq!(said(Language::English), kept);

    let spanish = said(Language::Spanish);
    let halloween = row(&spanish, "halloween").unwrap();
    assert_eq!(
        (halloween.title.as_str(), halloween.why.as_str()),
        ("Para noches de octubre", "Halloween es el 31 de octubre")
    );
    let party = spanish.rows.iter().find(|row| row.title == "Ada's party").unwrap();
    assert_eq!(party.why, "Hasta el 26 de octubre");
    let books = |edition: &Edition| -> Vec<Vec<String>> { edition.rows.iter().map(|row| row.books.clone()).collect() };
    assert_eq!(books(&spanish), books(&kept));
    assert_eq!(on(&db, OCTOBER), kept, "what is kept doesn't change");
}

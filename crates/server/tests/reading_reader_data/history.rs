use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use wordperch_core::java;
use wordperch_library::Library;
use wordperch_reading::restore::{self, Here, Incoming};
use wordperch_reading::stats::{self, BookHistory, FinishChange, GoalsChange, Stats};
use wordperch_reading::{archive, forget};
use wordperch_store::Error;

use super::{count, store};

const NOW: i64 = 1_772_625_600;
const DAY: i64 = 86_400;
const EARLIER: i64 = NOW - 90 * DAY;
const LATER: i64 = NOW - 2 * DAY;

fn read(db: &Connection, reader: &str, book: &str, minutes: i64) {
    db.execute(
        "INSERT INTO reader_reading_time(principal_id, book_id, hour, millis, words) VALUES(?, ?, ?, ?, ?)",
        params![reader, book, (NOW - DAY) / 3600, minutes * 60_000, minutes * 250],
    )
    .unwrap();
}

fn change(book: &str, at: Option<i64>, to: Option<i64>) -> FinishChange {
    FinishChange {
        book_id: book.to_owned(),
        at,
        to,
    }
}

fn a_history(db: &Connection) -> Result<(), Error> {
    read(db, "ann", "lantern", 30);
    read(db, "ann", "harbour", 10);
    read(db, "bob", "lantern", 5);
    for (book, at) in [("lantern", EARLIER), ("lantern", LATER), ("harbour", LATER)] {
        stats::change_finish(db, "ann", &change(book, None, Some(at)), NOW)?;
    }
    stats::change_finish(db, "bob", &change("lantern", None, Some(EARLIER)), NOW)?;
    let goals = GoalsChange {
        books_per_year: Some(12),
        minutes_per_day: Some(20),
        revision: 0,
    };
    stats::set_goals(db, "ann", &goals, NOW)?;
    Ok(())
}

fn shown(db: &Connection, reader: &str) -> Stats {
    stats::stats::<Library>(db, reader, &java::zone(None), NOW * 1000).unwrap()
}

fn book<'a>(stats: &'a Stats, id: &str) -> Option<&'a BookHistory> {
    stats.books.iter().find(|book| book.book_id == id)
}

fn exported(db: &Connection, reader: &str) -> Incoming {
    let written = archive::archive::<Library>(db, reader, NOW).unwrap();
    restore::parse(&serde_json::to_string(&written).unwrap()).expect("the export reads")
}

#[test]
fn a_finish_is_added_moved_and_removed_for_its_reader_only() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let mine = |at, to| stats::change_finish(db, "ann", &change("lantern", at, to), NOW);
            assert_eq!(mine(None, Some(EARLIER))?, [EARLIER]);
            assert_eq!(
                mine(None, Some(LATER))?,
                [EARLIER, LATER],
                "a second reading is a second finish"
            );
            assert_eq!(mine(Some(EARLIER), Some(EARLIER - DAY))?, [EARLIER - DAY, LATER]);
            assert!(matches!(
                mine(Some(EARLIER - DAY), Some(LATER)),
                Err(Error::Failure("finish_exists"))
            ));
            for (at, to) in [
                (None, Some(NOW + 3 * DAY)),
                (Some(EARLIER), None),
                (Some(1), Some(LATER)),
            ] {
                assert!(
                    matches!(mine(at, to), Err(Error::Failure("invalid_finish"))),
                    "{at:?} {to:?}"
                );
            }
            assert_eq!(mine(None, Some(NOW + 3600))?, [EARLIER - DAY, LATER, NOW]);

            let theirs = |at, to| stats::change_finish(db, "bob", &change("lantern", at, to), NOW);
            assert!(matches!(
                theirs(Some(LATER), None),
                Err(Error::Failure("invalid_finish"))
            ));
            assert_eq!(theirs(None, Some(LATER))?, [LATER]);
            assert_eq!(theirs(Some(LATER), None)?, [0_i64; 0]);
            assert_eq!(mine(Some(NOW), None)?, [EARLIER - DAY, LATER]);
            assert_eq!(shown(db, "ann").year.books_finished, 1, "the other one was last year");
            assert_eq!(count(db, "SELECT count(*) FROM reader_book_mark"), 0);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_history_comes_back_once_and_only_for_books_that_are_here() {
    let (_here, first) = store();
    let archive = first
        .write(|db| {
            a_history(db)?;
            Ok::<_, Error>(exported(db, "ann"))
        })
        .unwrap();
    assert_eq!(
        (archive.reading_time.len(), archive.finishes.len()),
        (2, 3),
        "only Ann's own"
    );

    let (_there, second) = store();
    let visible: HashSet<String> = ["lantern".to_owned()].into();
    let editions = HashMap::new();
    let here = Here {
        visible: &visible,
        editions: &editions,
    };
    second
        .write(|db| {
            read(db, "bob", "lantern", 5);
            let report = restore::restore::<Library>(db, "ann", &archive, &here, NOW)?;
            assert_eq!((report.reading_time, report.finishes, report.goals), (1, 2, 1));
            assert_eq!(report.missing_books.len(), 1);
            let mine = shown(db, "ann");
            let lantern = book(&mine, "lantern").unwrap();
            assert_eq!((lantern.minutes, &lantern.finishes), (30, &vec![EARLIER, LATER]));
            assert!(book(&mine, "harbour").is_none());
            assert_eq!((mine.month.minutes, mine.goals.books_per_year), (30, Some(12)));

            let again = restore::restore::<Library>(db, "ann", &archive, &here, NOW)?;
            assert_eq!((again.reading_time, again.finishes, again.goals), (0, 0, 0));
            assert_eq!(shown(db, "ann").books[0].minutes, 30, "nothing counts twice");
            let theirs = shown(db, "bob");
            assert_eq!((theirs.year.minutes, theirs.year.books_finished), (5, 0));
            assert_eq!(theirs.goals.books_per_year, None);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_forgotten_book_leaves_its_readers_history_and_nobody_elses() {
    let (_dir, store) = store();
    store
        .write(|db| {
            a_history(db)?;
            assert_eq!(shown(db, "ann").month.minutes, 40);
            forget::forget_book::<Library>(db, "ann", "lantern")?;
            let mine = shown(db, "ann");
            assert!(book(&mine, "lantern").is_none());
            assert_eq!((mine.month.minutes, mine.month.books_finished), (10, 1));
            assert_eq!(book(&mine, "harbour").unwrap().finishes, [LATER]);
            assert_eq!(mine.goals.books_per_year, Some(12));
            let kept = exported(db, "ann");
            assert_eq!((kept.reading_time.len(), kept.finishes.len()), (1, 1));

            forget::delete_profile(db, "ann")?;
            let gone = shown(db, "ann");
            assert_eq!((gone.books.len(), gone.days.len(), gone.goals.revision), (0, 0, 0));
            let theirs = shown(db, "bob");
            let lantern = book(&theirs, "lantern").unwrap();
            assert_eq!((lantern.minutes, &lantern.finishes), (5, &vec![EARLIER]));
            Ok::<_, Error>(())
        })
        .unwrap();
}

use rusqlite::Connection;
use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};
use wordperch_library::Library;
use wordperch_reading::position::{self, Saved, TvSave};
use wordperch_reading::{marks, starts};

use super::{NOW, check, found, note, place, spot};

fn save_in(
    db: &Connection,
    edition: &str,
    (href, offset): (&str, i32),
    expected: i32,
    reading: Reading,
) -> Result<i32, Option<i32>> {
    let request = CheckpointRequest {
        href: href.into(),
        offset,
        device: None,
        reading,
    };
    let operation = format!("reading-{edition}-{href}-{offset}-{expected}-{reading:?}");
    let saved = position::save(db, "ann", edition, &operation, expected, &request).unwrap();
    assert!(
        !matches!(saved, Saved::Conflict),
        "each save here has its own operation"
    );
    match saved {
        Saved::Saved(place) => Ok(place.revision),
        Saved::Stale(place) => Err(place.map(|place| place.revision)),
        Saved::Conflict => Err(None),
    }
}

const fn knows(began: i32) -> Reading {
    Reading {
        known: Some(began),
        begins: false,
    }
}

const BEGINS: Reading = Reading {
    known: None,
    begins: true,
};

fn began(db: &Connection, edition: &str) -> i32 {
    starts::began(db, "ann", edition).unwrap()
}

#[test]
fn a_place_from_before_a_new_reading_is_never_kept() {
    check(|db, old, new| {
        for (revision, offset) in [(0, 5), (1, 20), (2, 65)] {
            assert_eq!(
                save_in(db, old, ("old-2.xhtml", offset), revision, knows(0)),
                Ok(revision + 1)
            );
        }
        assert_eq!((began(db, old), began(db, new)), (0, 0));
        assert_eq!(save_in(db, old, ("old-1.xhtml", 0), 3, BEGINS), Ok(4));
        assert_eq!((began(db, old), began(db, new)), (4, 1));

        assert_eq!(save_in(db, old, ("old-2.xhtml", 70), 4, knows(0)), Err(Some(4)));
        assert_eq!(save_in(db, new, ("chapter-2.xhtml", 12), 0, knows(0)), Err(None));
        assert_eq!(save_in(db, old, ("old-1.xhtml", 9), 4, knows(4)), Ok(5));
        assert_eq!(
            save_in(db, old, ("old-1.xhtml", 12), 5, Reading::default()),
            Ok(6),
            "an app that says nothing about readings is served as before"
        );
        assert_eq!(began(db, old), 4);
    });
}

#[test]
fn starting_over_keeps_counting_where_the_last_reading_stopped() {
    check(|db, old, new| {
        assert_eq!(save_in(db, old, ("old-2.xhtml", 65), 0, knows(0)), Ok(1));
        assert_eq!(save_in(db, old, ("old-2.xhtml", 70), 1, knows(0)), Ok(2));
        marks::start_over(db, "ann", "book").unwrap();
        assert_eq!((place(db, old), began(db, old), began(db, new)), (None, 3, 1));
        for expected in [0, 2] {
            assert_eq!(save_in(db, old, ("old-2.xhtml", 80), expected, knows(0)), Err(None));
        }
        let tv = |expected_revision, reading| TvSave {
            href: "old-2.xhtml",
            offset: 80,
            expected_revision,
            saved_by: Some("TV"),
            reading,
        };
        let (saved, there) = position::save_tv(db, "ann", old, tv(Some(2), Reading::default())).unwrap();
        assert_eq!(
            (saved, there.href.as_str(), there.offset, there.revision),
            (false, "old-1.xhtml", 0, 0),
            "a TV that was showing the book is told where the new reading is"
        );
        marks::start_over(db, "ann", "book").unwrap();
        assert_eq!(began(db, old), 4, "starting over twice is two readings");
        assert!(!position::save_tv(db, "ann", old, tv(None, knows(3))).unwrap().0);
        assert_eq!(save_in(db, old, ("old-1.xhtml", 9), 0, knows(4)), Ok(4));
    });
}

#[test]
fn an_older_app_that_reads_again_begins_a_new_reading_too() {
    check(|db, old, _| {
        let last = position::section_hrefs(db, old).unwrap().pop().unwrap();
        let end = i32::try_from(position::section_text(db, old, &last).unwrap().unwrap().chars().count()).unwrap();
        let plain = Reading::default();
        assert_eq!(save_in(db, old, ("old-2.xhtml", 65), 0, plain), Ok(1));
        assert_eq!(save_in(db, old, ("old-1.xhtml", 0), 1, plain), Ok(2));
        assert_eq!(began(db, old), 0, "going back from the middle is the same reading");
        assert_eq!(save_in(db, old, (&last, end), 2, plain), Ok(3));
        assert_eq!(save_in(db, old, ("old-1.xhtml", 0), 3, plain), Ok(4));
        assert_eq!(began(db, old), 4);
    });
}

#[test]
fn a_book_that_ended_offline_gets_the_day_it_ended() {
    check(|db, old, _| {
        let days = |db: &Connection| -> Vec<i64> {
            let mut query = db.prepare("SELECT at FROM reader_finish_event ORDER BY at").unwrap();
            let found = query.query_map([], |r| r.get(0)).unwrap();
            found.collect::<rusqlite::Result<_>>().unwrap()
        };
        let ended = |at, begun| marks::Ended { at, begun };
        let finish = |ended| {
            marks::finished_on::<Library>(db, "ann", "book", ended, NOW)
                .unwrap()
                .finished
        };
        assert!(finish(ended(NOW - 500, None)));
        assert!(finish(ended(NOW - 500, None)), "sent twice, it counts once");
        assert_eq!(days(db), [NOW - 500]);
        marks::start_over(db, "ann", "book").unwrap();
        assert!(!finish(ended(NOW - 900, None)), "the reading that ended is over");
        assert_eq!(days(db), [NOW - 900, NOW - 500]);
        db.execute("DELETE FROM reading_start", []).unwrap();
        assert!(
            !finish(ended(NOW - 300, Some(NOW - 100))),
            "a recording was begun again since"
        );
        assert!(finish(ended(NOW + 900, None)));
        assert_eq!(days(db).last(), Some(&NOW), "a clock that runs ahead ends today");
        assert_eq!(place(db, old), None);
    });
}

#[test]
fn notes_bookmarks_and_finish_days_stay_through_every_new_reading() {
    check(|db, old, _| {
        assert_eq!(save_in(db, old, ("old-2.xhtml", 65), 0, knows(0)), Ok(1));
        let kept = note(db, "book", old, "old-2.xhtml", 12, "A ledger lay open on the desk.");
        db.execute(
            "INSERT INTO reader_bookmark VALUES('mark','ann','book',?1,'old-2.xhtml',12,'A ledger',2,1)",
            [old],
        )
        .unwrap();
        let ended = marks::Ended {
            at: NOW - 500,
            begun: None,
        };
        marks::finished_on::<Library>(db, "ann", "book", ended, NOW).unwrap();
        let stays = |after: &str| {
            let count = |table: &str| -> i64 {
                db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                    .unwrap()
            };
            assert_eq!(spot(&found(db, &kept)).1, 12, "{after}");
            assert_eq!(
                (count("reader_bookmark"), count("reader_finish_event")),
                (1, 1),
                "{after}"
            );
        };
        stays("the first reading");
        assert_eq!(save_in(db, old, ("old-1.xhtml", 0), 1, BEGINS), Ok(2));
        stays("reading again");
        marks::start_over(db, "ann", "book").unwrap();
        assert_eq!(place(db, old), None);
        stays("starting over");
    });
}

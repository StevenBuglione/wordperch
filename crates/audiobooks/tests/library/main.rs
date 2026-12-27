#![expect(
    clippy::unwrap_used,
    reason = "a folder or database that cannot be made fails the test"
)]

mod home;
mod tries;

use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;
use wordperch_audiobooks::Audiobooks;
use wordperch_audiobooks_api::{Audiobooks as _, Corrected, Correction, Guard, NewMusic, Saved, State};
use wordperch_content::audiobook::{Mark, Recording};
use wordperch_core::reading::checkpoint::Reading;
use wordperch_reading_api::music::{Choice, Kind};
use wordperch_store::Result;

use crate::home::{Home, asked, chapter, first, read};

#[test]
fn files_are_read_once_and_listed_to_those_who_may_open_the_library() {
    let home = Home::new();
    for number in 1..=3 {
        home.put(&format!("Tide/{number}.mp3"), &chapter(number));
    }
    let partly = home.scan_with(read, 2);
    assert_eq!((partly.found, partly.read, partly.remaining), (3, 2, 1));
    assert_eq!(home.listed(), []);
    let report = home.scan();
    assert_eq!((report.read, report.remaining, report.changed), (1, 0, true));
    let book = home.only();
    assert_eq!(book.listed.title, "The Tide");
    assert_eq!(book.listed.authors, ["A. Writer"]);
    assert_eq!(book.listed.length_ms, Some(180_000));
    assert_eq!((book.parts.len(), book.chapters.len()), (3, 3));
    let again = home.scan_with(|_| panic!("nothing is new"), 100);
    assert_eq!((again.read, again.changed), (0, false));
    assert_eq!(home.only(), book);
    assert_eq!(home.listed_in(&["others"]), []);
    assert_eq!(home.listed_in(&[]), []);
    let others = ["others".to_owned()];
    let hidden = |db: &Connection| -> Result<()> {
        assert!(Audiobooks::audiobook(db, asked(&others), &book.listed.id)?.is_none());
        assert!(Audiobooks::part(db, asked(&others), &book.listed.id, 0)?.is_none());
        assert!(Audiobooks::cover(db, asked(&others), &book.listed.id)?.is_none());
        Ok(())
    };
    home.store.read(hidden).unwrap();
}

#[test]
fn one_file_that_stops_the_reading_does_not_take_the_others_with_it() {
    let home = Home::new();
    home.put("Tide/1.mp3", &chapter(1));
    home.put("Tide/2.mp3", &chapter(2));
    let bad = home.path("Tide/bad.mp3");
    fs::write(&bad, "stop").unwrap();
    let stopped = |files: Vec<PathBuf>| {
        let bad = files.iter().any(|path| fs::read(path).unwrap() == b"stop");
        (!bad).then(|| read(files)).flatten()
    };
    home.scan_with(stopped, 100);
    let book = home.only();
    assert_eq!((book.parts.len(), book.left_out), (2, 1));
}

#[test]
fn a_place_is_kept_with_the_same_check_as_a_place_in_a_text() {
    let home = Home::new();
    for number in 1..=3 {
        home.put(&format!("Tide/{number}.mp3"), &chapter(number));
    }
    home.scan();
    let book = home.only();
    let Saved::Saved(place) = home.save(&book, 1, 5_000, first("operation-0000001")) else {
        panic!("the first place is saved")
    };
    assert_eq!((place.part, place.at_ms, place.revision), (1, 5_000, 1));
    assert_eq!(place.heard_ms, Some(65_000));
    assert_eq!(place.saved_by.as_deref(), Some("Kitchen phone"));
    let same = home.save(&book, 1, 5_000, first("operation-0000001"));
    assert_eq!(same, Saved::Saved(place.clone()));
    let reused = home.save(&book, 2, 0, first("operation-0000001"));
    assert_eq!(reused, Saved::Reused);
    let stale = home.save(&book, 2, 0, first("operation-0000002"));
    assert_eq!(stale, Saved::Stale(Some(place.clone())));
    let next = Guard::Revision {
        expected: 1,
        operation: "operation-0000003",
    };
    assert!(matches!(home.save(&book, 2, 90_000, next), Saved::Saved(place) if place.at_ms == 60_000));
    let shown = Guard::Shown { expected: Some(1) };
    assert!(matches!(home.save(&book, 0, 0, shown), Saved::Stale(Some(place)) if place.revision == 2));
    let shown = Guard::Shown { expected: Some(2) };
    assert!(matches!(home.save(&book, 0, 7, shown), Saved::Saved(place) if place.revision == 3));
    assert_eq!(home.save(&book, 9, 0, shown), Saved::OtherParts);
    assert_eq!(home.listed()[0].place.as_ref().map(|place| place.at_ms), Some(7));
}

#[test]
fn a_place_from_before_a_new_reading_is_never_kept() {
    let home = Home::new();
    for number in 1..=2 {
        home.put(&format!("Tide/{number}.mp3"), &chapter(number));
    }
    home.scan();
    let book = home.only();
    let knows = |known| {
        home.reading.set(Reading {
            known: Some(known),
            begins: false,
        });
    };
    let at = |expected, operation| Guard::Revision { expected, operation };
    let began = || {
        let books = ["books".to_owned()];
        let asked = asked(&books);
        home.store
            .read(|db| Audiobooks::began(db, asked, &book.listed.id))
            .unwrap()
    };
    let revision = |saved| match saved {
        Saved::Saved(place) => Ok(place.revision),
        Saved::Stale(place) => Err(place.map(|place| place.revision)),
        Saved::NotFound | Saved::OtherParts | Saved::Reused => Err(None),
    };
    knows(0);
    assert_eq!(revision(home.save(&book, 1, 5_000, at(0, "operation-0000001"))), Ok(1));
    home.reading.set(Reading {
        known: Some(0),
        begins: true,
    });
    assert_eq!(revision(home.save(&book, 0, 0, at(1, "operation-0000002"))), Ok(2));
    assert_eq!(began(), 2);
    knows(0);
    assert_eq!(
        revision(home.save(&book, 1, 6_000, at(2, "operation-0000003"))),
        Err(Some(2))
    );
    assert_eq!(
        revision(home.save(&book, 1, 6_000, Guard::Shown { expected: None })),
        Err(Some(2))
    );

    home.store
        .write(|tx| {
            Ok::<_, wordperch_store::Error>(Audiobooks::start_over(
                tx,
                "reader-1",
                std::slice::from_ref(&book.listed.id),
            )?)
        })
        .unwrap();
    assert_eq!((began(), home.only().listed.place), (3, None));
    knows(2);
    assert_eq!(
        revision(home.save(&book, 1, 7_000, at(0, "operation-0000004"))),
        Err(None)
    );
    home.reading.set(Reading::default());
    let shown = Guard::Shown { expected: Some(2) };
    assert_eq!(revision(home.save(&book, 1, 7_000, shown)), Err(None));

    assert_eq!(revision(home.save(&book, 1, 60_000, at(0, "operation-0000005"))), Ok(3));
    assert_eq!(revision(home.save(&book, 0, 0, at(3, "operation-0000006"))), Ok(4));
    assert_eq!(began(), 4, "an older app that listens again begins a new reading too");
}

#[test]
fn only_the_newest_saves_are_remembered() {
    let home = Home::new();
    home.put("Tide/1.mp3", &chapter(1));
    home.scan();
    let book = home.only();
    for expected in 0..80 {
        let operation = format!("operation-{expected:07}");
        let guard = Guard::Revision {
            expected,
            operation: &operation,
        };
        assert!(matches!(home.save(&book, 0, 0, guard), Saved::Saved(_)));
    }
    let kept: i64 = home
        .store
        .read(|db| {
            let count = "SELECT count(*) FROM audiobook_place_receipt";
            Ok::<_, wordperch_store::Error>(db.query_row(count, [], |r| r.get(0))?)
        })
        .unwrap();
    assert_eq!(kept, 64);
    assert!(matches!(
        home.save(&book, 0, 0, first("operation-0000000")),
        Saved::Stale(Some(_))
    ));
}

#[test]
fn a_place_follows_its_file_when_the_book_changes() {
    let home = Home::new();
    home.put("Tide/2.mp3", &chapter(2));
    home.put("Tide/3.mp3", &chapter(3));
    home.scan();
    let old = home.only();
    home.save(&old, 1, 5_000, first("operation-0000001"));
    home.put("Tide/1.mp3", &chapter(1));
    fs::rename(home.path("Tide/3.mp3"), home.path("Tide/last.mp3")).unwrap();
    assert!(home.scan().changed);
    let new = home.only();
    assert_eq!(new.listed.id, old.listed.id);
    let place = new.listed.place.clone().unwrap();
    assert_eq!((place.part, place.at_ms, place.revision), (2, 5_000, 2));
    assert_eq!(
        home.save(&old, 0, 0, Guard::Shown { expected: None }),
        Saved::OtherParts
    );
    fs::remove_file(home.path("Tide/last.mp3")).unwrap();
    home.scan();
    let place = home.only().listed.place.unwrap();
    assert_eq!((place.part, place.at_ms), (1, 0));
}

#[test]
fn a_book_that_went_away_and_came_back_elsewhere_keeps_its_place() {
    let home = Home::new();
    home.put("Tide/1.mp3", &chapter(1));
    home.put("Shore.m4b", &chapter(1));
    home.scan();
    let tide = home.listed().into_iter().find(|book| book.title == "The Tide").unwrap();
    let books = ["books".to_owned()];
    let tide = home
        .store
        .read(|db| Audiobooks::audiobook(db, asked(&books), &tide.id))
        .unwrap()
        .unwrap();
    home.save(&tide, 0, 5_000, first("operation-0000001"));
    let away = home.dir.path().join("away.mp3");
    fs::rename(home.path("Tide/1.mp3"), &away).unwrap();
    fs::remove_file(home.path("Shore.m4b")).unwrap();
    home.scan();
    assert_eq!(home.listed(), []);
    assert_eq!(home.save(&tide, 0, 0, Guard::Shown { expected: None }), Saved::NotFound);
    fs::create_dir(home.path("New")).unwrap();
    fs::rename(&away, home.path("New/one.mp3")).unwrap();
    home.scan();
    let back = home.only();
    assert_eq!(back.listed.id, tide.listed.id);
    assert_eq!(back.listed.place.map(|place| place.at_ms), Some(5_000));
}

#[test]
fn a_protected_book_is_listed_and_takes_no_place() {
    let home = Home::new();
    home.put("Bought.aax", &chapter(1));
    home.scan();
    let book = home.only();
    assert_eq!(book.listed.state, State::Protected);
    assert_eq!(book.parts, []);
    assert_eq!(home.save(&book, 0, 0, first("operation-0000001")), Saved::NotFound);
}

fn marked() -> Recording {
    let mark = |title: &str, start_ms, end_ms| Mark {
        title: Some(title.to_owned()),
        start_ms,
        end_ms: Some(end_ms),
    };
    Recording {
        marks: vec![
            mark("Dawn", 0, 20_000),
            mark("Noon", 20_000, 40_000),
            mark("Dusk", 40_000, 60_000),
        ],
        ..chapter(1)
    }
}

fn row(title: &str, part: u32, start: i64, end: i64) -> (String, u32, i64, Option<i64>) {
    (title.to_owned(), part, start, Some(end))
}

fn done(home: &Home, revision: u32, correction: Correction<'_>) -> Option<u32> {
    let Corrected::Done(now) = home.correct(revision, correction) else {
        return None;
    };
    Some(now.revision)
}

fn with_marks() -> Home {
    let home = Home::new();
    home.put("Tide.m4b", &marked());
    home.scan();
    home
}

const MIDDAY: Correction<'_> = Correction::Title {
    chapter: 1,
    title: " Midday ",
};

const LATER: Correction<'_> = Correction::Start {
    chapter: 1,
    start_ms: 25_000,
};

#[test]
fn a_correction_is_made_once_and_only_where_it_fits() {
    let home = with_marks();
    assert_eq!(done(&home, 0, MIDDAY), Some(1));
    assert_eq!(home.correct(0, MIDDAY), Corrected::Changed);
    for start_ms in [0, 40_000, -5] {
        let odd = Correction::Start { chapter: 1, start_ms };
        assert_eq!(home.correct(1, odd), Corrected::Refused, "{start_ms}");
    }
    assert_eq!(done(&home, 1, LATER), Some(2));
    let moved = [
        row("Dawn", 0, 0, 25_000),
        row("Midday", 0, 25_000, 40_000),
        row("Dusk", 0, 40_000, 60_000),
    ];
    assert_eq!(home.shown(), moved);
}

#[test]
fn removed_chapters_leave_their_time_to_the_ones_beside_them() {
    let home = with_marks();
    let remove = |chapter| Correction::Remove { chapter };
    assert_eq!(done(&home, 0, remove(0)), Some(1));
    assert_eq!(done(&home, 1, remove(1)), Some(2));
    assert_eq!(home.shown(), [row("Noon", 0, 0, 60_000)]);
    assert_eq!(home.correct(2, remove(0)), Corrected::Refused);
    assert_eq!(home.correct(2, remove(7)), Corrected::Refused);
}

#[test]
fn corrections_are_taken_back_one_by_one() {
    let home = with_marks();
    let mut seen = vec![home.shown()];
    let removed = [0, 1].map(|chapter| Correction::Remove { chapter });
    for (revision, correction) in (0..).zip([MIDDAY, LATER].into_iter().chain(removed)) {
        assert_eq!(done(&home, revision, correction), Some(revision + 1));
        seen.push(home.shown());
    }
    seen.pop();
    for (revision, before) in (1..=4).rev().zip(seen.into_iter().rev()) {
        assert_eq!(done(&home, revision, Correction::Undo), Some(revision - 1));
        assert_eq!(home.shown(), before);
    }
    assert_eq!(done(&home, 0, Correction::Undo), Some(0));
}

#[test]
fn a_chapter_title_is_a_line_of_text() {
    let home = Home::new();
    home.put("Tide.m4b", &marked());
    home.scan();
    let long = "a".repeat(301);
    for title in ["", "  ", "two\nlines", long.as_str()] {
        let odd = Correction::Title { chapter: 0, title };
        assert_eq!(home.correct(0, odd), Corrected::Refused, "{title:?}");
    }
}

#[test]
fn corrected_chapters_follow_their_file() {
    let home = Home::new();
    home.put("Tide/2.mp3", &chapter(2));
    home.put("Tide/3.mp3", &chapter(3));
    home.scan();
    let second = Correction::Title {
        chapter: 1,
        title: "The Storm",
    };
    assert!(matches!(home.correct(0, second), Corrected::Done(_)));
    assert_eq!(
        home.correct(1, Correction::Remove { chapter: 1 }),
        Corrected::Refused,
        "a file always has a chapter"
    );
    home.put("Tide/1.mp3", &chapter(1));
    fs::rename(home.path("Tide/3.mp3"), home.path("Tide/last.mp3")).unwrap();
    home.scan();
    assert_eq!(home.shown()[2], row("The Storm", 2, 0, 60_000));
    let away = home.dir.path().join("away");
    fs::rename(home.path("Tide"), &away).unwrap();
    home.scan();
    assert_eq!(home.listed(), []);
    fs::rename(&away, home.path("Back")).unwrap();
    home.scan();
    assert_eq!(home.shown()[2], row("The Storm", 2, 0, 60_000));
}

#[test]
fn music_stays_with_its_chapter_when_another_is_removed() {
    let home = Home::new();
    home.put("Tide.m4b", &marked());
    home.scan();
    let book = home.only();
    let quiet = Choice {
        kind: Kind::None,
        source: String::new(),
        item: String::new(),
        title: String::new(),
    };
    let chapters = ["heard:2".to_owned()];
    let change = NewMusic {
        on: None,
        chapters: Some(&chapters),
        choice: Some(Some(&quiet)),
    };
    let books = ["books".to_owned()];
    let music = || {
        let read = |db: &Connection| Audiobooks::music(db, asked(&books), &book.listed.id);
        let chosen = home.store.read(read).unwrap().unwrap();
        chosen
            .chapters
            .into_iter()
            .map(|(chapter, _)| chapter)
            .collect::<Vec<_>>()
    };
    home.store
        .write(|tx| Audiobooks::choose_music(tx, asked(&books), &book.listed.id, change, 200))
        .unwrap();
    assert_eq!(music(), ["heard:2"]);
    home.correct(0, Correction::Remove { chapter: 0 });
    assert_eq!(music(), ["heard:1"]);
    home.correct(1, Correction::Remove { chapter: 1 });
    assert_eq!(music(), [""; 0]);
    home.correct(2, Correction::Undo);
    home.correct(1, Correction::Undo);
    assert_eq!(music(), ["heard:2"]);
}

#[test]
fn numbers_that_only_count_the_chapters_are_not_shown() {
    let home = Home::new();
    let mut told = marked();
    for (number, mark) in (1..).zip(&mut told.marks) {
        mark.title = mark.title.take().map(|title| format!("{number:02} {title}"));
    }
    home.put("Tide.m4b", &told);
    home.scan();
    let titles = || home.shown().into_iter().map(|chapter| chapter.0).collect::<Vec<_>>();
    assert_eq!(titles(), ["Dawn", "Noon", "Dusk"]);
    let title = Correction::Title {
        chapter: 0,
        title: "01 First light",
    };
    assert!(matches!(home.correct(0, title), Corrected::Done(_)));
    assert_eq!(titles(), ["01 First light", "Noon", "Dusk"]);
}

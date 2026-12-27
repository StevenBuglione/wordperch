use wordperch_audiobooks_api::{Chapter, State};
use wordperch_content::audio::AudioFormat;
use wordperch_content::audiobook::{Mark, Recording};

use super::{Book, Heard, books, names};

fn told(album: &str, title: &str, number: Option<u32>) -> Recording {
    let named = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    Recording {
        format: Some(AudioFormat::Mp3),
        length_ms: Some(60_000),
        album: named(album),
        title: named(title),
        number,
        ..Recording::default()
    }
}

fn heard(path: &str, told: Recording) -> Heard {
    Heard {
        path: path.to_owned(),
        stamp: "1".to_owned(),
        bytes: 10,
        mark: path.to_owned(),
        told: Some(told),
    }
}

fn shown(books: &[Book]) -> Vec<(&str, Vec<&str>)> {
    books
        .iter()
        .map(|book| (book.title.as_str(), book.files.iter().map(String::as_str).collect()))
        .collect()
}

#[test]
fn a_folder_of_files_is_one_book_in_the_order_of_its_numbers() {
    let found = books(
        vec![
            heard("Tide/a.mp3", told("The Tide", "Third", Some(3))),
            heard("Tide/b.mp3", told("The Tide", "First", Some(1))),
            heard("Tide/c.mp3", told("The Tide", "Second", Some(2))),
        ],
        &[],
    );
    assert_eq!(
        shown(&found),
        [("The Tide", vec!["Tide/b.mp3", "Tide/c.mp3", "Tide/a.mp3"])]
    );
    let titles: Vec<_> = found[0]
        .chapters
        .iter()
        .map(|chapter| chapter.title.as_deref())
        .collect();
    assert_eq!(titles, [Some("First"), Some("Second"), Some("Third")]);
    assert_eq!(found[0].length_ms(), Some(180_000));
}

#[test]
fn names_order_files_whose_numbers_are_missing_or_repeat() {
    for number in [None, Some(1)] {
        let files = ["Tide/10.mp3", "Tide/9.mp3", "Tide/1.mp3"];
        let files = files.map(|path| heard(path, told("", "Same", number)));
        let found = books(files.to_vec(), &[]);
        assert_eq!(
            shown(&found),
            [("Tide", vec!["Tide/1.mp3", "Tide/9.mp3", "Tide/10.mp3"])]
        );
        assert!(found[0].chapters.iter().all(|chapter| chapter.title.is_none()));
    }
}

#[test]
fn discs_in_folders_of_their_own_belong_together() {
    let paths = [
        "A. Writer/Tide/CD 2/01.mp3",
        "A. Writer/Tide/CD 1/02.mp3",
        "A. Writer/Tide/CD 1/01.mp3",
    ];
    let numbers = [1, 2, 1];
    let files = paths
        .into_iter()
        .zip(numbers)
        .map(|(path, number)| heard(path, told("Tide (Disc 1)", "", Some(number))));
    let found = books(files.collect(), &["A. Writer/Tide/cover.jpg".to_owned()]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].files, [paths[2], paths[1], paths[0]]);
    assert_eq!(found[0].cover.as_deref(), Some("A. Writer/Tide/cover.jpg"));
    let beside = ["Tide CD1/1.mp3", "Tide CD2/1.mp3"].map(|path| heard(path, told("Tide", "", Some(1))));
    assert_eq!(
        shown(&books(beside.to_vec(), &[])),
        [("Tide", vec!["Tide CD1/1.mp3", "Tide CD2/1.mp3"])]
    );
}

#[test]
fn every_m4b_is_a_book_unless_its_name_says_it_is_a_piece() {
    let files = [
        "Shelf/The Tide.m4b",
        "Shelf/The Shore.m4b",
        "Shelf/The Reef Part 2.m4b",
        "Shelf/The Reef Part 1.m4b",
        "Shelf/The Cape (1 of 2).m4b",
        "Shelf/The Cape (2 of 2).m4b",
    ];
    let files = files.map(|path| heard(path, told("Shelf", "", None)));
    let found = books(files.to_vec(), &["Shelf/cover.jpg".to_owned()]);
    let mut sizes: Vec<_> = found.iter().map(|book| book.files.clone()).collect();
    sizes.sort();
    assert_eq!(
        sizes,
        [
            vec!["Shelf/The Cape (1 of 2).m4b", "Shelf/The Cape (2 of 2).m4b"],
            vec!["Shelf/The Reef Part 1.m4b", "Shelf/The Reef Part 2.m4b"],
            vec!["Shelf/The Shore.m4b"],
            vec!["Shelf/The Tide.m4b"],
        ]
    );
    assert!(found.iter().all(|book| book.cover.is_none()));
}

#[test]
fn single_files_of_different_albums_stay_apart() {
    let found = books(
        vec![
            heard("Writer/one.mp3", told("One", "", None)),
            heard("Writer/two.mp3", told("Two", "", None)),
            heard("loose.mp3", told("", "", None)),
            heard("other.mp3", told("", "", None)),
        ],
        &[],
    );
    let titles: Vec<_> = found.iter().map(|book| book.title.as_str()).collect();
    assert_eq!(titles, ["One", "Two", "loose", "other"]);
}

#[test]
fn a_file_without_an_album_joins_the_only_album_beside_it() {
    let found = books(
        vec![
            heard("Tide/1.mp3", told("The Tide", "", None)),
            heard("Tide/2.mp3", told("", "", None)),
        ],
        &[],
    );
    assert_eq!(shown(&found), [("The Tide", vec!["Tide/1.mp3", "Tide/2.mp3"])]);
}

#[test]
fn a_protected_book_says_so_and_has_nothing_to_play() {
    let locked = Recording {
        locked: true,
        format: None,
        ..told("Locked", "Locked", None)
    };
    let mut unread = heard("old.aa", Recording::default());
    unread.told = None;
    let found = books(
        vec![
            heard("locked.m4b", locked),
            heard("bought.aax", told("Bought", "Bought", None)),
            unread,
        ],
        &[],
    );
    assert_eq!(found.len(), 3);
    for book in &found {
        assert_eq!(book.state, State::Protected);
        assert_eq!(book.parts, []);
        assert_eq!(book.chapters, []);
    }
    assert!(found.iter().any(|book| book.title == "old"));
}

#[test]
fn a_broken_file_is_left_out_and_counted() {
    let mut broken = heard("Tide/2.mp3", Recording::default());
    broken.told = None;
    let whole = heard("Tide/1.mp3", told("", "", None));
    let found = books(vec![whole, broken.clone()], &[]);
    assert_eq!(found[0].state, State::Ready);
    assert_eq!((found[0].left_out, found[0].parts.len()), (1, 1));
    let found = books(vec![broken], &[]);
    assert_eq!(found[0].state, State::Unreadable);
}

#[test]
fn marks_inside_a_file_become_its_chapters() {
    let mark = |title: &str, start_ms| Mark {
        title: Some(title.to_owned()),
        start_ms,
        end_ms: None,
    };
    let marked = Recording {
        marks: vec![mark("One", 20), mark("Two", 30_000)],
        ..told("Tide", "Tide", None)
    };
    let late = Recording {
        marks: vec![mark("After the music", 5_000)],
        ..told("Tide", "Tide", None)
    };
    let found = books(vec![heard("Tide/1.mp3", marked), heard("Tide/2.mp3", late)], &[]);
    let chapter = |title: Option<&str>, part, start_ms, end_ms| Chapter {
        title: title.map(str::to_owned),
        part,
        start_ms,
        end_ms: Some(end_ms),
    };
    assert_eq!(
        found[0].chapters,
        [
            chapter(Some("One"), 0, 0, 30_000),
            chapter(Some("Two"), 0, 30_000, 60_000),
            chapter(None, 1, 0, 5_000),
            chapter(Some("After the music"), 1, 5_000, 60_000),
        ]
    );
}

#[test]
fn people_and_covers_come_from_the_files() {
    let told = Recording {
        author: Some("A. Writer; B. Writer; A. Writer".to_owned()),
        narrator: Some("N. Reader".to_owned()),
        cover: true,
        ..told("Tide", "", None)
    };
    let found = books(vec![heard("Tide/1.mp3", told)], &[]);
    assert_eq!(found[0].authors, ["A. Writer", "B. Writer"]);
    assert_eq!(found[0].narrator.as_deref(), Some("N. Reader"));
    assert_eq!(found[0].cover.as_deref(), Some("Tide/1.mp3"));
}

#[test]
fn numbers_in_names_are_read_carefully() {
    assert_eq!(names::shelf("Tide/Disc 2/1.mp3"), ("Tide", Some(2)));
    assert_eq!(names::shelf("CD 1/1.mp3"), ("CD 1", None));
    assert_eq!(names::shelf("Abcd 1/1.mp3"), ("Abcd 1", None));
    assert_eq!(names::shelf("1.mp3"), ("", None));
    assert_eq!(names::piece("Part 1"), None);
    assert_eq!(names::piece("Sampart 1"), None);
    assert_eq!(names::piece("Überfahrt – Teil 3"), Some(("überfahrt".to_owned(), 3)));
    assert_eq!(names::piece("Tide, file 2 of 9"), Some(("tide".to_owned(), 2)));
    assert_eq!(names::piece("One of 9"), None);
    assert_eq!(names::without_disc("Tide [CD 03]"), "tide");
    assert_eq!(names::without_disc("Disc 1"), "disc 1");
}

#[test]
fn a_number_in_a_series_counts_only_when_its_files_agree() {
    let numbers = |told_by: [Option<f64>; 3]| {
        let files = (1..).zip(told_by).map(|(part, series_number)| {
            let told = Recording {
                series_number,
                ..told("Tide", "", Some(part))
            };
            heard(&format!("Tide/{part}.mp3"), told)
        });
        books(files.collect(), &[])[0].series_number
    };
    assert_eq!(numbers([None; 3]), None);
    assert_eq!(numbers([Some(2.5); 3]), Some(2.5));
    assert_eq!(numbers([None, Some(2.0), None]), Some(2.0));
    assert_eq!(numbers([Some(1.0), Some(2.0), Some(3.0)]), None);
}

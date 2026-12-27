#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

#[path = "home_rows/editions.rs"]
mod editions;

use std::collections::BTreeSet;

use wordperch_core::language::Language;
use wordperch_library::home::shelves::{Ask, Book, History, MAX_BOOKS, MAX_ROWS, MIN_BOOKS, Row, Theme, curate};
use wordperch_library_api::home::date::Date;

const NOW: i64 = 1_800_000_000;
const MONTH: i64 = 30 * 24 * 3600;
const APRIL: &str = "2026-04-02";

pub(crate) fn day(text: &str) -> Date {
    Date::parse(text).unwrap()
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn alone(id: &str, writer: &str, words: i64, genres: &[&str]) -> Book {
    Book {
        id: id.into(),
        series: id.into(),
        series_books: 1,
        position: 1,
        words,
        writers: vec![writer.into()],
        genres: owned(genres),
        title: format!("Book {id}"),
        number: None,
        gathered: false,
    }
}

fn library() -> Vec<Book> {
    let mut books = Vec::new();
    for (series, writer) in [("s1", "A"), ("s2", "B"), ("s3", "C"), ("s4", "A")] {
        for position in 1..=4 {
            books.push(Book {
                series: series.into(),
                series_books: 4,
                position,
                ..alone(&format!("{series}-{position}"), writer, 120_000, &[])
            });
        }
    }
    books.extend((1..=7).map(|n| alone(&format!("d{n}"), "D", 90_000, &[])));
    books.extend((1..=4).map(|n| alone(&format!("e{n}"), "E", 20_000, &[])));
    books.extend((1..=3).map(|n| alone(&format!("w{n}"), "F", 80_000, &["Winter"])));
    books
}

fn history() -> History {
    History {
        finished: owned(&["s1-1", "s1-2", "s2-1", "s3-1", "s4-1", "d1"]),
        started: owned(&["d2", "d3", "d4", "s2-2"]),
        touched: [("d2", 7), ("d3", 8), ("d4", 9), ("s2-2", 1)]
            .map(|(id, months)| (id.to_owned(), NOW - months * MONTH))
            .into(),
        taken: Vec::new(),
        last_finished: None,
    }
}

fn also_finished(id: &str) -> History {
    let mut history = history();
    history.finished.push(id.into());
    history
}

fn theme(id: &str, books: &[&str]) -> Theme {
    Theme {
        theme: id.into(),
        title: format!("Row {id}"),
        why: format!("Because of {id}"),
        accent: "ink".into(),
        books: owned(books),
        lead: false,
        pinned: false,
    }
}

struct Home {
    day: &'static str,
    wpm: i64,
    books: Vec<Book>,
    history: History,
    themes: Vec<Theme>,
    missing_notes: bool,
    language: Language,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            day: APRIL,
            wpm: 250,
            books: library(),
            history: history(),
            themes: Vec::new(),
            missing_notes: true,
            language: Language::English,
        }
    }
}

impl Home {
    fn rows(&self) -> Vec<Row> {
        curate(&Ask {
            reader: "reader-1",
            day: day(self.day),
            now: NOW,
            wpm: self.wpm,
            books: &self.books,
            history: &self.history,
            themes: &self.themes,
            missing_notes: self.missing_notes,
            language: self.language,
        })
    }

    fn row(&self, id: &str) -> Option<Row> {
        self.rows().into_iter().find(|row| row.id == id)
    }

    fn themed(&self, theme: &str) -> Option<Row> {
        self.rows().into_iter().find(|row| row.theme.as_deref() == Some(theme))
    }
}

fn set(row: Option<Row>) -> BTreeSet<String> {
    row.unwrap().books.into_iter().collect()
}

fn ids(expected: &[&str]) -> BTreeSet<String> {
    owned(expected).into_iter().collect()
}

#[test]
fn next_in_your_series_offers_the_book_after_the_last_finished_and_nothing_later() {
    let home = Home::default();
    assert_eq!(set(home.row("series")), ids(&["s1-3", "s3-2", "s4-2"]));
    let offered: BTreeSet<String> = home.rows().into_iter().flat_map(|row| row.books).collect();
    for later in ["s1-4", "s2-3", "s2-4", "s3-3", "s3-4", "s4-3", "s4-4"] {
        assert!(
            !offered.contains(later),
            "{later} is past the next book of a series begun"
        );
    }
    assert!(!offered.contains("s2-2"), "a book being read stays in Continue reading");
}

#[test]
fn next_in_your_series_reads_by_number_and_says_which_books_are_missing() {
    let number = |book: &mut Book, numbers: [f64; 4]| {
        book.number = numbers.get(usize::try_from(book.position - 1).unwrap()).copied();
    };
    let mut home = Home {
        history: also_finished("s1-3"),
        ..Home::default()
    };
    for book in &mut home.books {
        match book.series.as_str() {
            "s1" => number(book, [1.0, 2.0, 2.5, 5.0]),
            "s3" => number(book, [1.0, 2.0, 4.0, 6.0]),
            _ => {}
        }
    }
    let row = home.row("series");
    assert_eq!(set(row.clone()), ids(&["s1-4", "s3-2", "s4-2"]));
    assert_eq!(
        row.unwrap().notes,
        [("s1-4".to_owned(), "Books 3 and 4 aren't in your library".to_owned())]
    );
    home.missing_notes = false;
    assert_eq!(home.row("series").unwrap().notes, []);

    home.history = history();
    home.books.iter_mut().find(|book| book.id == "s1-3").unwrap().position = 9;
    assert_eq!(
        set(home.row("series")),
        ids(&["s1-3", "s3-2", "s4-2"]),
        "2.5 follows 2 even where the library lists it last"
    );
}

#[test]
fn unread_from_authors_never_opens_a_series_in_the_middle() {
    let mut home = Home::default();
    assert_eq!(
        set(home.row("authors")),
        ids(&["d5", "d6", "d7"]),
        "no series begun, no book started and none finished"
    );
    home.books.extend((1..=3).map(|position| Book {
        series: "s5".into(),
        series_books: 3,
        position,
        ..alone(&format!("s5-{position}"), "D", 120_000, &[])
    }));
    assert_eq!(set(home.row("authors")), ids(&["d5", "d6", "d7", "s5-1"]));
}

#[test]
fn short_reads_take_under_two_hours_at_the_readers_speed() {
    let at = |wpm| Home { wpm, ..Home::default() }.row("short");
    assert_eq!(set(at(250)), ids(&["e1", "e2", "e3", "e4"]));
    assert_eq!(at(150), None, "20,000 words take over two hours");
    assert_eq!(set(at(5)), ids(&["e1", "e2", "e3", "e4"]), "no such speed: 250 is used");
}

#[test]
fn back_on_your_shelf_holds_books_left_for_six_months_the_latest_first() {
    let mut home = Home::default();
    assert_eq!(home.row("shelf").unwrap().books, ["d2", "d3", "d4"]);
    home.history.touched.insert("d2".into(), NOW - 6 * MONTH);
    assert_eq!(home.row("shelf"), None, "one was read less than six months ago");
}

#[test]
fn because_you_read_follows_the_last_finished_book_to_other_writers() {
    let mut home = Home {
        history: also_finished("seed"),
        ..Home::default()
    };
    home.history.last_finished = Some("seed".into());
    home.books.extend([
        Book {
            title: "The Glass Key".into(),
            ..alone("seed", "S", 80_000, &["Mystery", "Thriller"])
        },
        alone("t1", "T", 80_000, &["Mystery", "Thriller"]),
        alone("t2", "U", 80_000, &["mystery"]),
        alone("t3", "V", 80_000, &["Thriller"]),
        alone("t4", "S", 80_000, &["Mystery"]),
        alone("t5", "W", 80_000, &["Romance"]),
    ]);
    let because = home.row("because").unwrap();
    assert_eq!(because.title, "Because you read The Glass Key");
    assert_eq!(
        because.books.first().map(String::as_str),
        Some("t1"),
        "the closest first"
    );
    assert_eq!(set(Some(because)), ids(&["t1", "t2", "t3"]));
}

#[test]
fn a_themed_row_keeps_only_what_this_reader_has_and_has_not_read() {
    let mut home = Home {
        themes: vec![theme("club", &["z1", "z2", "d1", "s1-4", "w1", "w2"])],
        ..Home::default()
    };
    assert_eq!(home.themed("club"), None, "two books left are no row");
    home.themes = vec![theme("club", &["z1", "d1", "s1-4", "w1", "w2", "w3"])];
    let club = home.themed("club").unwrap();
    assert_eq!(club.books, ["w1", "w2", "w3"]);
    assert_eq!((club.id, club.why.as_str()), ("season", "Because of club"));
}

#[test]
fn a_themed_row_puts_the_readers_taste_first() {
    let mut home = Home {
        history: also_finished("g1"),
        themes: vec![theme("t", &["k1", "k2", "g2"])],
        ..Home::default()
    };
    home.books.extend([
        alone("g1", "R", 80_000, &["Mystery"]),
        alone("g2", "G", 80_000, &["Mystery"]),
        alone("k1", "K", 80_000, &["Romance"]),
        alone("k2", "K", 80_000, &["Romance"]),
    ]);
    assert_eq!(home.themed("t").unwrap().books, ["g2", "k1", "k2"]);
}

#[test]
fn at_most_five_rows_in_a_fixed_order_with_each_book_once() {
    let mut home = Home {
        themes: vec![
            theme("late", &["p1", "p2", "p3", "w1"]),
            theme("winter", &["w1", "w2", "w3"]),
        ],
        ..Home::default()
    };
    home.books
        .extend((1..=6).map(|n| alone(&format!("p{n}"), "P", 80_000, &[])));
    let names = |rows: &[Row]| -> Vec<String> {
        rows.iter()
            .map(|row| row.theme.clone().unwrap_or_else(|| row.id.to_owned()))
            .collect()
    };
    home.themes.pop();
    assert_eq!(names(&home.rows()), ["series", "authors", "short", "shelf", "late"]);
    home.themes.push(theme("pinned", &["p4", "p5", "p6"]));
    home.themes.last_mut().unwrap().pinned = true;
    let rows = home.rows();
    assert_eq!(rows.len(), MAX_ROWS);
    assert_eq!(
        names(&rows),
        ["series", "authors", "shelf", "late", "pinned"],
        "a pinned theme has room, and short reads go"
    );
    assert!(rows.last().unwrap().lead);
    let all: Vec<&String> = rows.iter().flat_map(|row| &row.books).collect();
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
    for row in &rows {
        assert!((MIN_BOOKS..=MAX_BOOKS).contains(&row.books.len()), "{}", row.title);
    }
}

#[test]
fn a_row_needs_three_books_and_shows_at_most_twelve() {
    let mut home = Home {
        history: History {
            finished: owned(&["s1-1", "s2-1"]),
            ..History::default()
        },
        ..Home::default()
    };
    assert_eq!(home.row("series"), None, "two next books are no row");
    home.books
        .extend((5..=40).map(|n| alone(&format!("e{n}"), "E", 20_000, &[])));
    assert_eq!(home.row("short").unwrap().books.len(), MAX_BOOKS);
}

#[test]
fn hidden_and_queued_books_stay_off_the_rows() {
    let mut home = Home::default();
    home.history.taken = owned(&["e1"]);
    assert_eq!(set(home.row("short")), ids(&["e2", "e3", "e4"]));
    home.history.taken = owned(&["e1", "e2"]);
    assert_eq!(home.row("short"), None);
}

#[test]
fn the_rows_hold_all_day_and_change_with_the_day() {
    let on = |day| Home {
        day,
        books: (1..=40).map(|n| alone(&format!("x{n}"), "E", 10_000, &[])).collect(),
        ..Home::default()
    };
    assert_eq!(on(APRIL).rows(), on(APRIL).rows());
    assert_ne!(
        on(APRIL).row("short").unwrap().books,
        on("2026-04-03").row("short").unwrap().books
    );
}

#[test]
fn a_shelf_is_the_same_in_spanish_but_for_its_words() {
    let english = Home::default();
    let spanish = Home {
        language: Language::Spanish,
        ..Home::default()
    };
    let (english, spanish) = (english.rows(), spanish.rows());
    let picked = |rows: &[Row]| -> Vec<Vec<String>> { rows.iter().map(|row| row.books.clone()).collect() };
    assert_eq!(picked(&english), picked(&spanish));
    let told: Vec<&str> = spanish.iter().map(|row| row.title.as_str()).collect();
    assert!(told.contains(&"Lo siguiente en tus series"), "{told:?}");
    for (one, other) in english.iter().zip(&spanish) {
        assert_ne!((&one.title, &one.why), (&other.title, &other.why));
        for ((_, said), (_, dicho)) in one.notes.iter().zip(&other.notes) {
            assert!(said.contains("in your library") && dicho.contains("en tu biblioteca"));
        }
    }
}

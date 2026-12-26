use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordperch_testkit::large::{Library, MATURE};

use super::server::Server;
use super::{CHANGED, ids, places};

const WHOLE: usize = 0;
const LIMITED: usize = 1;
const LONG_AGO: usize = 90;
const LONG_AGO_AND_RECENT: usize = 110;
const LONG: i32 = 400;
const SHORT: i32 = 80;

struct Wanted<'a> {
    name: &'a str,
    writer: usize,
    pages: i32,
    volumes: usize,
}

fn add(library: &mut Library, wanted: &Wanted<'_>) -> i32 {
    let id = library.add_series(wanted.name, CHANGED[0]);
    for volume in 2..=wanted.volumes {
        library.add_book(id, &format!("{} {volume}", wanted.name), CHANGED[0]);
    }
    let made = library.series.iter_mut().find(|s| s.id == id).unwrap();
    for (book, number) in made.books.iter_mut().zip(1..) {
        (book.writer, book.pages) = (wanted.writer, wanted.pages);
        book.number = (wanted.volumes > 1).then_some(number);
    }
    id
}

fn alone(library: &mut Library, name: &str, writer: usize, pages: i32) -> i32 {
    let volumes = 1;
    add(
        library,
        &Wanted {
            name,
            writer,
            pages,
            volumes,
        },
    )
}

fn begun(library: &mut Library, id: i32) {
    for book in &mut library.series.iter_mut().find(|s| s.id == id).unwrap().books {
        book.read = book.pages / 3;
    }
}

fn shelves_of_every_kind() -> Library {
    let mut library = Library::generate(LONG_AGO, 77);
    for (name, writer) in [("Left One", 11), ("Left Two", 12), ("Left Three", 13)] {
        let id = alone(&mut library, name, writer, LONG);
        begun(&mut library, id);
    }
    let filler = Wanted {
        name: "Filler",
        writer: 10,
        pages: LONG,
        volumes: LONG_AGO_AND_RECENT,
    };
    add(&mut library, &filler);
    let id = alone(&mut library, "Being Read", 14, LONG);
    begun(&mut library, id);
    let made_up: Vec<i32> = library
        .series
        .iter()
        .filter(|s| !["Left", "Bein"].contains(&s.name.get(..4).unwrap_or_default()))
        .map(|s| s.id)
        .collect();
    for id in made_up {
        library.hide(id);
    }
    for (name, writer) in [("Harbor", 21), ("Lantern", 22), ("Quarry", 23)] {
        let volumes = 3;
        add(
            &mut library,
            &Wanted {
                name,
                writer,
                pages: LONG,
                volumes,
            },
        );
    }
    for name in ["Known One", "Known Two", "Known Three", "Known Four"] {
        alone(&mut library, name, 21, LONG);
    }
    let grown_up = alone(&mut library, "Known Grown Up", 21, LONG);
    let elsewhere = alone(&mut library, "Known Elsewhere", 21, LONG);
    for series in &mut library.series {
        if series.id == grown_up {
            series.books.iter_mut().for_each(|book| book.age = MATURE);
        }
        if series.id == elsewhere {
            series.section = 2;
        }
    }
    for n in 0..20 {
        alone(&mut library, &format!("Brief {n}"), 40 + n, SHORT);
    }
    library
}

struct Home<'a> {
    server: &'a Server,
    reader: usize,
    names: BTreeMap<String, String>,
}

impl<'a> Home<'a> {
    fn of(server: &'a Server, reader: usize) -> Self {
        let names = places(server)
            .into_iter()
            .map(|(id, place)| (id, place.title))
            .collect();
        Self { server, reader, names }
    }

    fn mark(&self, title: &str, mark: &Value) {
        let (book, _) = self.names.iter().find(|(_, name)| *name == title).unwrap();
        let cookie = format!("cookie: {}\r\n", self.server.readers[self.reader]);
        let path = format!("me/books/{book}/marks");
        let marked = self.server.send("PUT", &path, &cookie, Some(mark)).unwrap();
        assert!(marked.status < 300, "{title}: {}", marked.json());
    }

    fn finish_each_first(&self) {
        for title in ["Quarry", "Lantern", "Harbor"] {
            self.mark(title, &json!({"finished": true}));
        }
    }

    fn titles(&self, books: &Value) -> Vec<&str> {
        ids(books).iter().map(|id| self.names[id].as_str()).collect()
    }

    fn read(&self) -> Value {
        self.server.get(self.reader, "home")
    }

    fn row(&self, home: &Value, id: &str) -> Vec<&str> {
        let shelves = home["shelves"].as_array().unwrap();
        let mut found = shelves
            .iter()
            .find(|shelf| shelf["id"] == id)
            .map_or_default(|shelf| self.titles(&shelf["books"]));
        found.sort_unstable();
        found
    }
}

fn row_ids(home: &Value) -> Vec<String> {
    ids(&home["shelves"])
}

#[test]
fn home_shows_the_rows_in_order_and_keeps_them() {
    let server = Server::holding(shelves_of_every_kind());
    let mine = Home::of(&server, WHOLE);
    assert_eq!(row_ids(&mine.read()), ["short", "shelf"], "nothing is finished yet");
    mine.finish_each_first();
    let home = mine.read();
    assert_eq!(row_ids(&home), ["series", "authors", "short", "shelf", "because"]);
    assert_eq!(mine.row(&home, "series"), ["Harbor 2", "Lantern 2", "Quarry 2"]);
    assert_eq!(
        mine.row(&home, "authors"),
        [
            "Known Elsewhere",
            "Known Four",
            "Known Grown Up",
            "Known One",
            "Known Three",
            "Known Two"
        ]
    );
    let shown: Vec<String> = home["shelves"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|shelf| ids(&shelf["books"]))
        .collect();
    super::each_once(&shown, "Home's rows");
    for later in ["Harbor 3", "Lantern 3", "Quarry 3"] {
        assert!(!shown.iter().any(|id| mine.names[id] == later), "{later} is offered");
    }
    assert_eq!(mine.read()["shelves"], home["shelves"], "the same all day");
    let slowly = server.get(WHOLE, "home?wpm=120");
    assert_eq!(mine.row(&slowly, "short"), Vec::<&str>::new(), "over two hours each");
}

#[test]
fn books_left_for_six_months_move_between_continue_reading_and_their_row() {
    let server = Server::holding(shelves_of_every_kind());
    let mine = Home::of(&server, WHOLE);
    let home = mine.read();
    assert_eq!(mine.row(&home, "shelf"), ["Left One", "Left Three", "Left Two"]);
    assert_eq!(mine.names[home["featured"]["id"].as_str().unwrap()], "Being Read");
    assert_eq!(mine.titles(&home["reading"]), Vec::<&str>::new());

    mine.mark("Left Two", &json!({"hidden": true}));
    let home = mine.read();
    assert_eq!(mine.row(&home, "shelf"), Vec::<&str>::new(), "two are no row");
    let mut back = mine.titles(&home["reading"]);
    back.sort_unstable();
    assert_eq!(back, ["Left One", "Left Three"]);
}

#[test]
fn a_limited_readers_rows_hold_only_books_they_may_open() {
    let server = Server::holding(shelves_of_every_kind());
    let theirs = Home::of(&server, LIMITED);
    theirs.finish_each_first();
    let home = theirs.read();
    assert_eq!(theirs.row(&home, "series"), ["Harbor 2", "Lantern 2", "Quarry 2"]);
    assert_eq!(
        theirs.row(&home, "authors"),
        ["Known Four", "Known One", "Known Three", "Known Two"]
    );
    for hidden in ["Known Grown Up", "Known Elsewhere"] {
        assert!(!home.to_string().contains(hidden), "{hidden}");
    }
    theirs.mark("Known Four", &json!({"hidden": true}));
    theirs.mark("Known One", &json!({"next": true}));
    assert_eq!(theirs.row(&theirs.read(), "authors"), Vec::<&str>::new());
}

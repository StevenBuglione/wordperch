use std::collections::BTreeSet;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wordperch_testkit::large::{Library, MATURE};

use super::ages::{MARKED, library_of_mixed_ratings, listed_again, rate, series};
use super::places;
use super::server::{Reply, Server};

const WHOLE: usize = 0;
const LIMITED: usize = 1;
const SHARED_WRITER: usize = 0;
const HIDDEN_WRITER: usize = 1;
const HIDDEN: [&str; 3] = ["Mixed", "Raised", "Afar"];

struct App<'a> {
    server: &'a Server,
    signed: String,
}

impl<'a> App<'a> {
    fn of(server: &'a Server, reader: usize) -> Self {
        let made = server.act(reader, "me/reading-apps", &json!({"label": "Synthetic"}));
        assert_eq!(made.status, 201, "{}", made.json());
        let made = made.json();
        let words = |value: &Value| value.as_str().unwrap().to_owned();
        let both = format!("{}:{}", words(&made["password"]["login"]), words(&made["secret"]));
        Self {
            server,
            signed: format!("authorization: Basic {}\r\n", STANDARD.encode(both)),
        }
    }

    fn asks(&self, target: &str) -> Reply {
        self.server.exchange("GET", target, &self.signed, None).unwrap()
    }

    fn status(&self, target: &str) -> u16 {
        self.asks(target).status
    }

    fn whole(&self, feed: &str) -> String {
        let (mut target, mut read) = (Some(format!("/opds/{feed}")), String::new());
        while let Some(path) = target {
            let reply = self.asks(&path);
            assert_eq!(reply.status, 200, "{path}");
            let page = String::from_utf8(reply.body).unwrap();
            target = page
                .split("<link ")
                .find(|link| link.contains("rel=\"next\""))
                .map(|link| between(link, "href=\"", "\"").to_owned());
            read.push_str(&page);
        }
        read
    }

    fn entries(&self, feed: &str) -> Vec<Entry> {
        self.whole(feed).split("<entry>").skip(1).map(Entry::read).collect()
    }

    fn marked(&self, feed: &str) -> BTreeSet<String> {
        let titles = self.entries(feed).into_iter().map(|entry| entry.title);
        titles
            .filter_map(|title| Some(title.strip_prefix(MARKED)?.trim().to_owned()))
            .collect()
    }

    fn entry(&self, feed: &str, title: &str) -> Option<Entry> {
        let wanted = format!("{MARKED} {title}");
        self.entries(feed).into_iter().find(|entry| entry.title == wanted)
    }
}

struct Entry {
    title: String,
    text: String,
}

impl Entry {
    fn read(text: &str) -> Self {
        Self {
            title: between(text, "<title>", "</title>").to_owned(),
            text: text.to_owned(),
        }
    }

    fn feed(&self) -> String {
        between(&self.text, "href=\"/opds/", "\"").to_owned()
    }
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    text.split_once(before).unwrap().1.split_once(after).unwrap().0
}

fn names(titles: &[&str]) -> BTreeSet<String> {
    titles.iter().map(|&title| title.to_owned()).collect()
}

fn library_with_two_writers() -> Library {
    let mut library = library_of_mixed_ratings();
    library.writers[SHARED_WRITER] = format!("{MARKED} Shared");
    library.writers[HIDDEN_WRITER] = format!("{MARKED} Grown");
    let grown = series(&mut library, "Nightfall", 1, &[MATURE, MATURE]);
    for series in &mut library.series {
        let ours = series.name.starts_with(MARKED);
        for book in &mut series.books {
            book.writer = match (ours, series.id == grown) {
                (_, true) => HIDDEN_WRITER,
                (true, _) => SHARED_WRITER,
                (false, _) => book.writer.max(HIDDEN_WRITER + 1),
            };
        }
    }
    library
}

#[test]
fn every_feed_shows_only_what_its_reader_may_open() {
    let server = Server::holding(library_with_two_writers());
    let (whole, limited) = (App::of(&server, WHOLE), App::of(&server, LIMITED));
    let open = names(&["Unrated", "Unrated 2", "Young", "Young 2"]);
    let several = names(&["Unrated", "Young"]);

    for (feed, alone) in [
        ("recent", Some("Afar")),
        ("search?q=quokka", Some("Afar")),
        ("series", None),
    ] {
        let every = whole.marked(feed);
        for hidden in ["Mixed", "Raised", "Afar Mixed", "Nightfall"].into_iter().chain(alone) {
            assert!(every.contains(hidden), "{feed} lacks {hidden} for the other reader");
        }
    }
    assert_eq!(limited.marked("recent"), open);
    assert_eq!(limited.marked("search?q=quokka"), open);
    assert_eq!(limited.marked("series"), several);
    for title in HIDDEN {
        assert_eq!(limited.marked(&format!("search?q={title}")), names(&[]), "{title}");
    }

    assert_eq!(whole.marked("authors"), names(&["Shared", "Grown"]));
    assert_eq!(limited.marked("authors"), names(&["Shared"]));
    let shared = limited.entry("authors", "Shared").unwrap();
    assert!(shared.text.contains(">4 books"), "{}", shared.text);
    assert_eq!(limited.marked(&shared.feed()), open);
    let grown = whole.entry("authors", "Grown").unwrap().feed();
    assert_eq!(whole.marked(&grown), names(&["Nightfall", "Nightfall 2"]));
    assert_eq!(limited.status(&format!("/opds/{grown}")), 404);

    for title in ["Mixed", "Raised", "Nightfall", "Afar Mixed"] {
        let feed = whole.entry("series", title).unwrap().feed();
        assert!(whole.marked(&feed).contains(title));
        assert_eq!(limited.status(&format!("/opds/{feed}")), 404, "{title}");
    }
    let feed = limited.entry("series", "Young").unwrap().feed();
    assert_eq!(limited.marked(&feed), names(&["Young", "Young 2"]));
}

#[test]
fn covers_and_downloads_open_only_for_a_reader_who_may_open_the_book() {
    let server = Server::holding(library_with_two_writers());
    let (whole, limited) = (App::of(&server, WHOLE), App::of(&server, LIMITED));
    for (book, place) in places(&server) {
        let Some(title) = place.title.strip_prefix(MARKED) else {
            continue;
        };
        let opens = ["Unrated", "Young"].iter().any(|open| title.trim().starts_with(open));
        for part in ["cover", "file"] {
            let target = format!("/opds/books/{book}/{part}");
            assert_eq!(whole.status(&target), 200, "{part} of{title}");
            assert_eq!(
                limited.status(&target),
                if opens { 200 } else { 404 },
                "{part} of{title}"
            );
        }
    }
}

#[test]
fn a_book_rated_past_the_limit_leaves_the_reading_feed() {
    let server = Server::holding(library_with_two_writers());
    let limited = App::of(&server, LIMITED);
    let places = places(&server);
    let (book, place) = places.iter().find(|(_, p)| p.title == "Quokka Unrated").unwrap();
    assert_eq!(limited.marked("reading"), names(&[]));
    begins(&server, book);
    assert_eq!(limited.marked("reading"), names(&["Unrated"]));
    let whole = App::of(&server, WHOLE).marked("reading");
    assert!(!whole.contains("Unrated"), "another reader's place is not theirs");

    rate(&server, place.series, Some(MATURE));
    listed_again(&server);
    assert_eq!(limited.marked("reading"), names(&[]));
    assert_eq!(limited.status(&format!("/opds/books/{book}/file")), 404);
}

fn begins(server: &Server, book: &str) {
    let opened = server.act(LIMITED, &format!("books/{book}/prepare"), &json!({}));
    let edition = opened.json()["editionId"].as_str().unwrap().to_owned();
    let manifest = server.get(LIMITED, &format!("editions/{edition}/manifest"));
    let headers = format!(
        "cookie: {}\r\nif-none-match: *\r\nidempotency-key: synthetic-place-0001\r\nwordperch-reader: {}\r\n",
        server.readers[LIMITED],
        server.get(LIMITED, "me")["id"].as_str().unwrap(),
    );
    let place = json!({"href": manifest["blocks"][0]["href"], "offset": 3});
    let path = format!("editions/{edition}/progress");
    let saved = server.send("PUT", &path, &headers, Some(&place)).unwrap();
    assert_eq!(saved.status, 200, "{} {manifest}", saved.json());
}

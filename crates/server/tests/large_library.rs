#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a failed step fails the test, and a missing JSON field reads as null"
)]

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::time::Instant;

use flate2::read::GzDecoder;
use serde_json::{Value, json};
use wordperch_store::BUSY_TIMEOUT;
use wordperch_testkit::large::Library;

#[path = "large_library/ages.rs"]
mod ages;
#[path = "large_library/feeds.rs"]
mod feeds;
#[path = "large_library/home_rows.rs"]
mod home_rows;
#[path = "large_library/offline.rs"]
mod offline;
#[path = "large_library/paging.rs"]
mod paging;
#[path = "large_library/server.rs"]
mod server;

use server::{PAGE, Server};

const BOOKS: usize = 600;
const FEW_BOOKS: usize = 200;
const CHANGED: [&str; 4] = [
    "2027-01-01T00:00:00",
    "2027-01-02T00:00:00",
    "2027-01-03T00:00:00",
    "2027-01-04T00:00:00",
];

fn ids(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|entry| {
            entry["id"]
                .as_str()
                .map_or_else(|| entry["id"].to_string(), str::to_owned)
        })
        .collect()
}

fn page(server: &Server, reader: usize, list: &str, cursor: Option<&str>) -> (Vec<String>, Option<String>) {
    let path = cursor.map_or_else(|| list.to_owned(), |cursor| format!("{list}&cursor={cursor}"));
    let shown = server.get(reader, &path);
    (ids(&shown["books"]), shown["nextCursor"].as_str().map(str::to_owned))
}

fn rest(server: &Server, reader: usize, list: &str, from: Option<&str>) -> Vec<String> {
    let (mut all, mut cursor) = page(server, reader, list, from);
    while let Some(next) = cursor {
        let (more, after) = page(server, reader, list, Some(&next));
        assert!(!more.is_empty(), "{list} ends in an empty page");
        all.extend(more);
        cursor = after;
    }
    all
}

fn each_once(books: &[String], list: &str) {
    let distinct: HashSet<&String> = books.iter().collect();
    assert_eq!(distinct.len(), books.len(), "{list} shows a book twice");
}

#[derive(Debug, Clone)]
struct Place {
    series: i32,
    chapter: i32,
    position: i64,
    title: String,
}

fn places(server: &Server) -> HashMap<String, Place> {
    let db = server.database();
    let mut query = db
        .prepare(
            "SELECT book_id, CAST(upstream_series AS INTEGER),
                 CASE upstream_chapter WHEN '0' THEN -1 ELSE CAST(upstream_chapter AS INTEGER) END, position, title
             FROM catalog_book",
        )
        .unwrap();
    query
        .query_map([], |row| {
            let place = Place {
                series: row.get(1)?,
                chapter: row.get(2)?,
                position: row.get(3)?,
                title: row.get(4)?,
            };
            Ok((row.get(0)?, place))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

type Change = fn(&Server, &Place, &str);

#[test]
fn every_order_pages_every_book_once_and_the_same_way_twice() {
    let server = Server::started(BOOKS);
    let counts = server.get(0, "books")["counts"].clone();
    assert_eq!(counts["all"], BOOKS);
    for sort in ["added", "title", "author"] {
        let mut by_status = 0;
        for status in ["all", "unread", "reading", "finished"] {
            let list = format!("books?sort={sort}&status={status}");
            let all = rest(&server, 0, &list, None);
            each_once(&all, &list);
            assert_eq!(counts[status], all.len(), "{list}");
            assert_eq!(all, rest(&server, 0, &list, None), "{list} changes its order");
            by_status += if status == "all" { 0 } else { all.len() };
        }
        assert_eq!(by_status, BOOKS, "{sort}: every book is unread, being read or finished");
    }
}

fn stop_inside_a_series(server: &Server, list: &str) -> (Vec<String>, String, Place) {
    let places = places(server);
    let size = |series| places.values().filter(|p| p.series == series).count();
    let (mut shown, mut cursor) = page(server, 0, list, None);
    loop {
        let next = cursor.unwrap();
        let place = &places[shown.last().unwrap()];
        let earlier = shown.iter().rev().skip(1).any(|b| places[b].series == place.series);
        if earlier && size(place.series) > 4 && place.position + 1 < i64::try_from(size(place.series)).unwrap() {
            return (shown, next, place.clone());
        }
        let (more, after) = page(server, 0, list, Some(&next));
        shown.extend(more);
        cursor = after;
    }
}

fn chapter_at(server: &Server, series: i32, position: i64) -> i32 {
    places(server)
        .values()
        .find(|p| p.series == series && p.position == position)
        .unwrap()
        .chapter
}

#[test]
fn a_book_added_or_removed_mid_paging_neither_repeats_nor_skips_another() {
    let server = Server::started(BOOKS);
    let changes: [(&str, Change); 4] = [
        ("an earlier book of the series goes", |server, last, at| {
            let gone = chapter_at(server, last.series, last.position - 1);
            server.kavita.change(|library| library.remove_book(gone, at));
        }),
        ("the last book shown goes", |server, last, at| {
            server.kavita.change(|library| library.remove_book(last.chapter, at));
        }),
        ("the series gains a first book", |server, last, at| {
            server
                .kavita
                .change(|library| library.add_first_book(last.series, "A Prologue", at));
        }),
        ("other series come and go", |server, last, at| {
            server.kavita.change(|library| {
                library.add_series("A Newcomer", at);
                library.hide(last.series);
            });
        }),
    ];
    for sort in ["added", "title", "author"] {
        for ((what, change), at) in changes.iter().zip(CHANGED) {
            let list = format!("books?sort={sort}&status=all");
            let before = rest(&server, 0, &list, None);
            let (mut shown, next, place) = stop_inside_a_series(&server, &list);
            change(&server, &place, &format!("{at}{sort}"));
            server.refresh();
            shown.extend(rest(&server, 0, &list, Some(&next)));
            each_once(&shown, &format!("{list}, {what}"));
            let left = places(&server);
            let kept = |books: &[String]| -> Vec<String> {
                books
                    .iter()
                    .filter(|b| before.contains(b) && left.contains_key(*b))
                    .cloned()
                    .collect()
            };
            assert_eq!(kept(&shown), kept(&before), "{list}, {what}");
        }
    }
}

#[test]
fn finishing_a_book_mid_paging_does_not_shift_the_books_being_read() {
    let mut library = Library::generate(BOOKS, 77);
    library.start_every(25);
    let server = Server::holding(library);
    let list = "books?sort=title&status=reading";
    let before = rest(&server, 0, list, None);
    assert!(before.len() > PAGE + 2, "{} books are being read", before.len());
    let (mut shown, next) = page(&server, 0, list, None);
    let cookie = format!("cookie: {}\r\n", server.readers[0]);
    let path = format!("me/books/{}/marks", shown[0]);
    let marked = server
        .send("PUT", &path, &cookie, Some(&json!({"finished": true})))
        .unwrap();
    assert!(marked.status < 300, "{} {}", marked.status, marked.json());
    assert!(!rest(&server, 0, list, None).contains(&shown[0]));
    shown.extend(rest(&server, 0, list, next.as_deref()));
    assert_eq!(shown, before);
}

fn found(server: &Server, reader: usize, words: &str) -> Value {
    server.get(reader, &format!("search?query={}", words.replace(' ', "%20")))
}

#[test]
fn search_keeps_to_each_readers_libraries_and_age_limit() {
    let server = Server::started(BOOKS);
    let places = places(&server);
    let allowed: HashSet<i32> = server
        .kavita
        .change(|library| {
            library
                .listed()
                .filter(|s| s.section == 1)
                .flat_map(|s| &s.books)
                .filter(|b| b.age < wordperch_testkit::large::MATURE)
                .map(|b| b.id)
                .collect()
        })
        .unwrap();
    let single: HashMap<i32, i32> = server
        .kavita
        .change(|library| library.listed().map(|s| (s.id, s.books[0].id)).collect())
        .unwrap();
    let may_see = |book: &str| {
        let place = &places[book];
        let chapter = if place.chapter < 0 {
            single[&place.series]
        } else {
            place.chapter
        };
        allowed.contains(&chapter)
    };
    let (mut hidden, mut shared) = (0, 0);
    for words in ["lantern", "the", "river", "marlow", "ada", "ember", "i"] {
        let whole = ids(&found(&server, 0, words)["books"]);
        let limited = found(&server, 1, words);
        hidden += whole.iter().filter(|b| !may_see(b)).count();
        shared += ids(&limited["books"]).len();
        for book in ids(&limited["books"]) {
            assert!(may_see(&book), "{words}: {}", places[&book].title);
        }
        let series = ids(&limited["series"]);
        for id in series {
            let books = server.get(1, &format!("series/{id}"));
            assert!(ids(&books["books"]).iter().all(|b| may_see(b)), "{words}: series {id}");
        }
    }
    assert!(hidden > 0 && shared > 0, "{hidden} hidden, {shared} shared");

    let all: HashSet<String> = rest(&server, 1, "books?sort=title", None).into_iter().collect();
    let expected: HashSet<String> = places.keys().filter(|b| may_see(b)).cloned().collect();
    assert_eq!(all, expected);

    let secret = places
        .iter()
        .find(|(id, p)| !may_see(id) && p.title.is_ascii() && p.title.len() < 60)
        .unwrap();
    let exact = |reader| ids(&found(&server, reader, &secret.1.title)["books"]);
    assert!(exact(0).contains(secret.0));
    assert!(!exact(1).contains(secret.0));

    let (_, next) = page(&server, 0, "books?sort=title", None);
    let borrowed = server.ask(1, &format!("books?sort=title&cursor={}", next.unwrap()), "");
    assert_eq!(borrowed.status, 422, "a cursor is only its reader's");
}

#[test]
fn search_follows_each_refresh() {
    let server = Server::started(BOOKS);
    assert_eq!(ids(&found(&server, 0, "quokka")["books"]).len(), 0);
    let (renamed, size) = server
        .kavita
        .change(|library| {
            let (id, size) = library
                .listed()
                .find(|s| s.section == 1 && s.books.len() == 3)
                .map(|s| (s.id, s.books.len()))
                .unwrap();
            library.rename(id, "Zephyr Quokka", CHANGED[0]);
            library.add_series("Wobbegong Tides", CHANGED[0]);
            (id, size)
        })
        .unwrap();
    server.refresh();
    assert_eq!(ids(&found(&server, 0, "quokka")["books"]).len(), size);
    assert_eq!(ids(&found(&server, 0, "quokka")["series"]).len(), 1);
    assert_eq!(ids(&found(&server, 0, "wobbegong")["books"]).len(), 1);
    assert_eq!(found(&server, 0, "wobegong")["suggestion"], "Wobbegong");

    server.kavita.change(|library| library.hide(renamed));
    server.refresh();
    let gone = found(&server, 0, "quokka");
    assert!(ids(&gone["books"]).is_empty() && ids(&gone["series"]).is_empty());
}

#[test]
fn a_refresh_reads_only_what_changed_and_the_catalog_answers_meanwhile() {
    let server = Server::started(FEW_BOOKS);
    server.refresh();
    server.kavita.take_calls();
    server.refresh();
    assert_eq!(server.kavita.take_calls().get("Series/series-detail"), None);
    server.covers_checked();

    let (first, searched) = (server.get(0, "books?sort=title"), found(&server, 0, "lantern"));
    let home = server.get(0, "home");
    let whole = rest(&server, 0, "books?sort=title", None);
    assert_eq!(whole.len(), FEW_BOOKS);
    server.kavita.change(|library| {
        let ids: Vec<i32> = library.listed().map(|s| s.id).step_by(20).take(3).collect();
        for id in ids {
            library.revise(id, CHANGED[1]);
        }
    });
    server.kavita.hold_details();
    server.begin_refresh();
    server.until("the refresh reads what changed", || {
        server.kavita.details_waiting() == 3
    });
    assert_eq!(server.get(0, "books?sort=title")["books"], first["books"]);
    assert_eq!(found(&server, 0, "lantern"), searched);
    assert_eq!(server.get(0, "home")["shelves"], home["shelves"]);
    assert_eq!(rest(&server, 0, "books?sort=title", None), whole);
    assert_eq!(server.kavita.details_waiting(), 3, "the refresh was still running");
    server.kavita.release_details();
    server.refreshed();
    assert_eq!(server.kavita.take_calls().get("Series/series-detail"), Some(&3));
}

#[test]
fn browsing_during_a_refresh_waits_for_no_writer() {
    let server = Server::started(FEW_BOOKS);
    let asks = ["home", "books?sort=title", "search?query=lantern", "series", "authors"];
    for path in asks {
        server.get(0, path);
    }
    server.kavita.change(|library| {
        let id = library.listed().next().unwrap().id;
        library.revise(id, CHANGED[1]);
    });
    server.kavita.hold_details();
    server.begin_refresh();
    server.until("the refresh is under way", || server.kavita.details_waiting() == 1);
    let writer = server.database();
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    let asked = Instant::now();
    for path in asks {
        server.get(0, path);
    }
    let taken = asked.elapsed();
    writer.execute_batch("ROLLBACK").unwrap();
    server.kavita.release_details();
    assert!(taken < BUSY_TIMEOUT, "a reader waited {taken:?} for the writer");
    server.refreshed();
}

const GZIP: &str = "accept-encoding: gzip\r\n";

fn alike(server: &Server, path: &str) -> (server::Reply, server::Reply) {
    let without_cursor = |reply: &server::Reply| {
        let mut said = reply.json();
        said["nextCursor"] = Value::Null;
        said
    };
    let mut plain = server.ask(0, path, "");
    loop {
        let packed = server.ask(0, path, GZIP);
        let after = server.ask(0, path, "");
        if without_cursor(&after) == without_cursor(&plain) {
            return (plain, packed);
        }
        plain = after;
    }
}

#[test]
fn a_client_that_takes_gzip_reads_the_same_replies_in_fewer_bytes() {
    let server = Server::started(BOOKS);
    server.covers_checked();
    let unpacked = |reply: &server::Reply| {
        let mut plain = Vec::new();
        GzDecoder::new(reply.body.as_slice()).read_to_end(&mut plain).unwrap();
        plain
    };
    for path in ["home", "books", "series", "authors"] {
        let (plain, packed) = alike(&server, path);
        assert_eq!((plain.status, packed.status), (200, 200));
        assert_eq!(
            (plain.header("content-encoding"), packed.header("content-encoding")),
            (None, Some("gzip")),
            "{path}"
        );
        assert_eq!(
            (plain.header("vary"), packed.header("vary")),
            (Some("Accept-Encoding"), Some("Accept-Encoding"))
        );
        assert_eq!(
            packed.header("content-length"),
            Some(packed.body.len().to_string().as_str())
        );
        assert!(
            packed.body.len() * 2 < plain.body.len(),
            "{path}: {} of {}",
            packed.body.len(),
            plain.body.len()
        );
        let (plain, mut packed): (Value, Value) = (plain.json(), serde_json::from_slice(&unpacked(&packed)).unwrap());
        if path == "books" {
            packed["nextCursor"] = plain["nextCursor"].clone();
        }
        assert_eq!(packed, plain, "{path}");
    }
    let echoed = server.ask(0, "search?query=the", GZIP);
    assert!(echoed.body.len() > 1_400);
    assert_eq!(
        echoed.header("content-encoding"),
        None,
        "a search reply holds the words asked for"
    );
    assert_eq!(echoed.json()["query"], "the");
}

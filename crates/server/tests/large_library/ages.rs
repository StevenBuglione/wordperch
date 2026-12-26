use std::collections::BTreeSet;

use serde_json::{Value, json};
use wordperch_testkit::large::{Library, MATURE, Restriction, TEEN};

use super::server::{PAGE, Server};
use super::{CHANGED, FEW_BOOKS, each_once, found, ids, page, places, rest};

const LIMITED: usize = 1;
pub(super) const MARKED: &str = "Quokka";

pub(super) fn series(library: &mut Library, name: &str, section: i32, ages: &[i32]) -> i32 {
    let id = library.add_series(&format!("{MARKED} {name}"), CHANGED[0]);
    for number in 1..ages.len() {
        library.add_book(id, &format!("{MARKED} {name} {}", number + 1), CHANGED[0]);
    }
    let made = library.series.iter_mut().find(|s| s.id == id).unwrap();
    made.section = section;
    for ((book, age), number) in made.books.iter_mut().zip(ages).zip(1..) {
        book.age = *age;
        book.number = (ages.len() > 1).then_some(number);
    }
    id
}

pub(super) fn rate(server: &Server, id: i32, rating: Option<i32>) {
    server.kavita.change(|library| {
        library.series.iter_mut().find(|s| s.id == id).unwrap().rated = rating;
    });
}

pub(super) fn listed_again(server: &Server) {
    server.begin_refresh();
    server.get(LIMITED, "books");
    server.until("both readers are listed again", || {
        server.count("SELECT min(finished_at) FROM catalog_sync") > 1 && server.unfinished() == 0
    });
}

pub(super) fn library_of_mixed_ratings() -> Library {
    let mut library = Library::generate(FEW_BOOKS, 77);
    series(&mut library, "Unrated", 1, &[0, 0]);
    series(&mut library, "Young", 1, &[3, 0]);
    series(&mut library, "Mixed", 1, &[0, 3, MATURE]);
    series(&mut library, "Afar", 2, &[0]);
    series(&mut library, "Afar Mixed", 2, &[0, MATURE]);
    let raised = series(&mut library, "Raised", 1, &[0, TEEN]);
    library.series.iter_mut().find(|s| s.id == raised).unwrap().rated = Some(MATURE);
    library
}

fn kavita_allows(server: &Server, limit: Option<Restriction>) -> BTreeSet<i32> {
    let allowed = |rating: i32| limit.is_none_or(|l| rating <= l.rating && (l.unknowns || rating != 0));
    server
        .kavita
        .change(|library| {
            library
                .listed()
                .filter(|s| s.section == 1 && allowed(s.rating()))
                .map(|s| s.id)
                .collect()
        })
        .unwrap()
}

fn shelf(server: &Server) -> BTreeSet<String> {
    let mut titles = BTreeSet::new();
    let mut path = "books?sort=title".to_owned();
    loop {
        let page = server.get(LIMITED, &path);
        titles.extend(
            page["books"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b["title"].as_str().unwrap().to_owned())
                .filter(|title| title.starts_with(MARKED)),
        );
        let Some(next) = page["nextCursor"].as_str() else {
            return titles;
        };
        path = format!("books?sort=title&cursor={next}");
    }
}

fn titles(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| format!("{MARKED} {name}")).collect()
}

fn everywhere(server: &Server) -> Vec<(&'static str, String)> {
    let mut shown: Vec<(&str, String)> = [
        "home",
        "series",
        "authors",
        "me/inbox",
        "me/shelves",
        "note-drafts",
        "search?query=quokka",
        "search?query=raised",
        "search?query=mixed",
    ]
    .into_iter()
    .map(|path| (path, server.get(LIMITED, path).to_string()))
    .collect();
    shown.push(("books", format!("{:?}", shelf(server))));
    shown
}

fn never(server: &Server, hidden: &[&str]) {
    for (path, text) in everywhere(server) {
        for name in hidden {
            assert!(!text.contains(&format!("{MARKED} {name}")), "{path} shows {name}");
        }
    }
}

#[test]
fn a_limited_reader_sees_only_the_series_kavita_shows_them() {
    let server = Server::holding(library_of_mixed_ratings());
    assert_eq!(shelf(&server), titles(&["Unrated", "Unrated 2", "Young", "Young 2"]));
    never(&server, &["Mixed", "Raised", "Afar"]);
    let places = places(&server);
    let allowed = kavita_allows(
        &server,
        Some(Restriction {
            rating: TEEN,
            unknowns: true,
        }),
    );
    let all = rest(&server, LIMITED, "books?sort=title", None);
    assert!(all.iter().all(|book| allowed.contains(&places[book].series)));

    for (book, place) in places.iter().filter(|(_, p)| p.title.starts_with(MARKED)) {
        let opens = allowed.contains(&place.series);
        for path in [format!("books/{book}"), format!("books/{book}/bookmarks")] {
            let status = server.ask(LIMITED, &path, "").status;
            assert_eq!(status, if opens { 200 } else { 404 }, "{path}: {}", place.title);
        }
        let prepared = server.act(LIMITED, &format!("books/{book}/prepare"), &json!({}));
        assert_eq!(prepared.status, if opens { 200 } else { 404 }, "{}", place.title);
    }

    let made = server.act(
        LIMITED,
        "me/agents",
        &json!({"label": "Synthetic", "allowChanges": false}),
    );
    assert_eq!(made.status, 201, "{}", made.json());
    let secret = made.json()["secret"].as_str().unwrap().to_owned();
    let answer = server
        .agent(&secret, "search_library", &json!({"query": "quokka"}))
        .to_string();
    assert!(answer.contains("Quokka Unrated"), "{answer}");
    for name in ["Mixed", "Raised", "Afar"] {
        assert!(
            !answer.contains(&format!("{MARKED} {name}")),
            "an agent hears of {name}"
        );
    }
}

#[test]
fn a_shelf_pages_only_what_the_limited_reader_may_open() {
    let server = Server::holding(library_of_mixed_ratings());
    let places = places(&server);
    let allowed = kavita_allows(
        &server,
        Some(Restriction {
            rating: TEEN,
            unknowns: true,
        }),
    );
    let opens = |book: &String| allowed.contains(&places[book].series);
    let made = |reader: usize, shelf: &Value| {
        let reply = server.act(reader, "me/shelves", shelf);
        assert_eq!(reply.status, 200, "{}", reply.json());
        reply.json()["id"].as_str().unwrap().to_owned()
    };
    let paged = |reader: usize, list: &str| {
        let books = rest(&server, reader, list, None);
        each_once(&books, list);
        books
    };

    let all = paged(0, "books?sort=title");
    let marked = all.iter().filter(|book| places[*book].title.starts_with(MARKED));
    let others = all.iter().filter(|book| !places[*book].title.starts_with(MARKED));
    let chosen: Vec<String> = marked.chain(others.take(PAGE * 4)).cloned().collect();
    let shared = made(
        0,
        &json!({"kind": "collection", "name": "Shared", "sort": "manual", "shared": true}),
    );
    let added = server.act(0, &format!("me/shelves/{shared}/books"), &json!({"add": chosen}));
    assert_eq!(added.status, 200, "{}", added.json());

    let list = format!("books?shelf={shared}&sort=shelf");
    assert_eq!(paged(0, &list), chosen);
    let theirs: Vec<String> = chosen.iter().filter(|book| opens(book)).cloned().collect();
    assert!(
        theirs.len() > PAGE * 2 && theirs.len() < chosen.len(),
        "{}",
        theirs.len()
    );
    assert_eq!(paged(LIMITED, &list), theirs);

    let cursor = page(&server, 0, &list, None).1.unwrap();
    let borrowed = server.ask(LIMITED, &format!("{list}&cursor={cursor}"), "");
    assert_eq!(
        (borrowed.status, &borrowed.json()["code"]),
        (422, &json!("invalid_catalog_cursor")),
        "a cursor is only good for its own reader"
    );

    let smart = made(
        LIMITED,
        &json!({"kind": "smart", "name": "Unread", "sort": "title", "rules": {"states": ["unread"]}}),
    );
    let mut unread = paged(LIMITED, &format!("books?shelf={smart}&sort=title"));
    let mut expected = paged(LIMITED, "books?sort=title&status=unread");
    assert!(unread.len() > PAGE && unread.iter().all(opens));
    unread.sort();
    expected.sort();
    assert_eq!(unread, expected);
}

#[test]
fn a_changed_limit_holds_at_once_and_after_the_next_listing() {
    let server = Server::holding(library_of_mixed_ratings());
    let places = places(&server);
    let limit = |rating, unknowns| Some(Restriction { rating, unknowns });
    let changes: [(Option<Restriction>, &[&str]); 7] = [
        (limit(TEEN, false), &["Young"]),
        (limit(1, true), &["Unrated", "Unrated 2"]),
        (limit(0, true), &["Unrated", "Unrated 2"]),
        (limit(0, false), &[]),
        (limit(TEEN, true), &["Unrated", "Unrated 2", "Young", "Young 2"]),
        (
            None,
            &[
                "Unrated",
                "Unrated 2",
                "Young",
                "Young 2",
                "Mixed",
                "Mixed 2",
                "Mixed 3",
                "Raised",
                "Raised 2",
            ],
        ),
        (limit(TEEN, true), &["Unrated", "Unrated 2", "Young", "Young 2"]),
    ];
    for (now, expected) in changes {
        server.kavita.hold_details();
        server.kavita.restrict(now);
        let allowed = kavita_allows(&server, now);
        for list in ["books?sort=title", "books?sort=added"] {
            for book in ids(&server.get(LIMITED, list)["books"]) {
                assert!(
                    allowed.contains(&places[&book].series),
                    "{now:?} {list}: {}",
                    places[&book].title
                );
            }
        }
        if now.is_some() {
            never(&server, &["Mixed", "Raised", "Afar"]);
        }
        server.kavita.release_details();
        server.until("the new limit is listed", || server.unfinished() == 0);
        assert_eq!(shelf(&server), titles(expected), "{now:?}");
    }
}

#[test]
fn a_book_whose_series_is_rated_up_closes_while_it_is_being_read() {
    let server = Server::holding(library_of_mixed_ratings());
    let places = places(&server);
    let (book, place) = places.iter().find(|(_, p)| p.title == "Quokka Unrated").unwrap();
    let opened = server.act(LIMITED, &format!("books/{book}/prepare"), &json!({}));
    let edition = opened.json()["editionId"].as_str().unwrap().to_owned();
    let manifest = server.get(LIMITED, &format!("editions/{edition}/manifest"));
    let block = format!(
        "editions/{edition}/blocks/{}",
        manifest["blocks"][0]["id"].as_str().unwrap()
    );
    let cookie = format!("cookie: {}\r\n", server.readers[LIMITED]);
    let queued = server.send(
        "PUT",
        &format!("me/books/{book}/marks"),
        &cookie,
        Some(&json!({"next": true})),
    );
    assert!(queued.unwrap().status < 300);
    assert_eq!(server.ask(LIMITED, &block, "").status, 200);
    assert!(server.get(LIMITED, "home").to_string().contains("Quokka Unrated"));
    let kept = || server.count(&format!("SELECT count(*) FROM offline_access WHERE work_id='{book}'"));
    assert_eq!(kept(), 1);

    rate(&server, place.series, Some(MATURE));
    let progress = format!("editions/{edition}/progress");
    for path in [
        &block,
        &progress,
        &format!("editions/{edition}/manifest"),
        &format!("books/{book}"),
    ] {
        let refused = server.ask(LIMITED, path, "");
        assert_eq!(
            (refused.status, &refused.json()["code"]),
            (404, &json!("book_not_found")),
            "{path}"
        );
    }
    assert_eq!(kept(), 0);
    listed_again(&server);
    assert_eq!(server.count("SELECT count(*) FROM offline_access"), 0);
    never(&server, &["Unrated"]);
    assert!(ids(&found(&server, 0, "quokka unrated")["books"]).contains(book));

    rate(&server, place.series, None);
    listed_again(&server);
    assert!(shelf(&server).contains("Quokka Unrated"));
    assert_eq!(server.ask(LIMITED, &block, "").status, 200);
}

fn lend(server: &Server, title: &str) -> (String, u16, Value) {
    let places = places(server);
    let book = places.iter().find(|(_, p)| p.title == title).unwrap().0.clone();
    let borrower = server.get(0, &format!("books/{book}/loans"))["candidates"][0]["id"].clone();
    let lent = server.act(0, &format!("books/{book}/loans"), &json!({ "borrower": borrower }));
    (book, lent.status, lent.json()["code"].clone())
}

#[test]
fn a_loan_never_goes_past_the_borrowers_limit() {
    let server = Server::holding(library_of_mixed_ratings());
    for title in ["Quokka Mixed", "Quokka Raised", "Quokka Afar Mixed"] {
        let (_, status, reason) = lend(&server, title);
        assert_eq!((status, reason), (403, json!("loan_age_limit")), "{title}");
    }
    let (book, status, reason) = lend(&server, "Quokka Afar");
    assert_eq!(status, 201, "{reason}");
    assert_eq!(server.ask(LIMITED, &format!("books/{book}"), "").status, 200);
    assert!(server.get(LIMITED, "home").to_string().contains("Quokka Afar"));

    server.kavita.restrict(Some(Restriction {
        rating: TEEN,
        unknowns: false,
    }));
    for (path, text) in everywhere(&server) {
        let message = path == "me/inbox" && text.contains(&format!("lent you {MARKED} Afar"));
        assert!(
            message || !text.contains(&format!("{MARKED} Afar")),
            "{path} shows a loan past the limit"
        );
        assert!(!text.contains(&book), "{path} links to it");
    }
    assert_eq!(server.ask(LIMITED, &format!("books/{book}"), "").status, 404);
}

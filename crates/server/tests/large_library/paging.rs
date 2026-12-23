use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use wordperch_testkit::large::{Library, MATURE, Restriction};

use super::server::{PAGE, Server};
use super::{CHANGED, FEW_BOOKS, each_once, page, rest};

const LONGEST_CURSOR: usize = 1024;

#[test]
fn a_series_added_while_the_first_listing_runs_repeats_no_book() {
    let server = Server::started(FEW_BOOKS);
    server.kavita.hold_details();
    server.kavita.restrict(Some(Restriction {
        rating: MATURE,
        unknowns: true,
    }));
    let list = "books?sort=added";
    let (mut shown, mut cursor) = page(&server, 1, list, None);
    let mut added = 0;
    while let Some(next) = cursor {
        assert!(next.starts_with("live."), "Kavita is asked until the listing is in");
        if added < 5 {
            added += 1;
            server
                .kavita
                .change(|library| library.add_series(&format!("Newcomer {added}"), CHANGED[0]));
        }
        let (more, after) = page(&server, 1, list, Some(&next));
        shown.extend(more);
        cursor = after;
    }
    server.kavita.release_details();
    each_once(&shown, list);
    let first_section = server
        .kavita
        .change(|library| library.listed().filter(|s| s.section == 1).count())
        .unwrap();
    assert_eq!(shown.len() + added, first_section);
}

#[test]
fn the_longest_names_still_page() {
    let mut library = Library::generate(FEW_BOOKS, 77);
    let long = |letter: &str| letter.repeat(200);
    let mut made = Vec::new();
    for (n, letter) in ["\u{1D538}", "漢", "\"", "\\", "\u{1F4D6}"].iter().enumerate() {
        library.writers[n] = long(letter);
        for _ in 0..PAGE {
            made.push((library.add_series(&long(letter), CHANGED[0]), n));
        }
    }
    for (id, writer) in made {
        let series = library.series.iter_mut().find(|s| s.id == id).unwrap();
        for book in &mut series.books {
            book.writer = writer;
        }
    }
    let total = library.books();
    let server = Server::holding(library);
    for sort in ["author", "title"] {
        let list = format!("books?sort={sort}");
        let all = rest(&server, 0, &list, None);
        each_once(&all, &list);
        assert_eq!(all.len(), total, "{list}");
        let mut cursor = None;
        loop {
            cursor = page(&server, 0, &list, cursor.as_deref()).1;
            let Some(next) = &cursor else { break };
            assert!(next.len() <= LONGEST_CURSOR, "{list}: {} characters", next.len());
        }
    }
}

#[test]
fn a_reading_app_follows_the_shelf_to_its_end() {
    let server = Server::started(FEW_BOOKS);
    let made = server.act(0, "me/reading-apps", &json!({"label": "Synthetic"})).json();
    let words = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
    let (login, secret) = (words(&made["password"]["login"]), words(&made["secret"]));
    let signed = format!(
        "authorization: Basic {}\r\n",
        STANDARD.encode(format!("{login}:{secret}"))
    );
    let mut target = Some("/opds/recent".to_owned());
    let mut shown = Vec::new();
    while let Some(path) = target {
        let reply = server.exchange("GET", &path, &signed, None).unwrap();
        assert_eq!(reply.status, 200, "{path}");
        let feed = String::from_utf8(reply.body).unwrap();
        shown.extend(feed.split("<entry>").skip(1).map(|entry| {
            entry
                .split("<id>")
                .nth(1)
                .unwrap()
                .split('<')
                .next()
                .unwrap()
                .to_owned()
        }));
        assert!(shown.len() <= FEW_BOOKS, "the feed starts again");
        target = feed
            .split("<link ")
            .find(|link| link.contains("rel=\"next\""))
            .map(|link| {
                link.split("href=\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap()
                    .to_owned()
            });
    }
    each_once(&shown, "/opds/recent");
    assert_eq!(shown.len(), FEW_BOOKS);
}

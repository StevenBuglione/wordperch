use serde_json::{Value, json};
use wordperch_testkit::large::Library;

use super::ages::{MARKED, series};
use super::server::{PASSPHRASE, Reply, Server};
use super::{FEW_BOOKS, places};

const READER: usize = 0;
const OTHER: usize = 1;
const A_MONTH: i64 = 30 * 86_400;
const TOO_BIG: i64 = 9_000_000_000_000;

fn holding(names: &[(&str, usize)]) -> Server {
    let mut library = Library::generate(FEW_BOOKS, 77);
    for (name, books) in names {
        series(&mut library, name, 1, &vec![3; *books]);
    }
    Server::holding(library)
}

fn book(server: &Server, name: &str) -> String {
    let title = format!("{MARKED} {name}");
    let found = places(server).into_iter().find(|(_, place)| place.title == title);
    found.unwrap().0
}

fn prepare(server: &Server, reader: usize, book: &str) -> Reply {
    server.act(reader, &format!("books/{book}/prepare"), &json!({}))
}

fn opens(server: &Server, reader: usize, book: &str) -> String {
    let opened = prepare(server, reader, book);
    assert_eq!(opened.status, 200, "{}", opened.json());
    opened.json()["editionId"].as_str().unwrap().to_owned()
}

fn refusal(reply: &Reply) -> (u16, Value) {
    (reply.status, reply.json()["code"].clone())
}

fn library_is_away() -> (u16, Value) {
    (503, json!("upstream_unavailable"))
}

fn kept(server: &Server, book: &str) -> bool {
    server.count(&format!(
        "SELECT count(*) FROM reading_edition e JOIN offline_original o ON o.sha256=e.source_sha256
         WHERE e.series_id='{book}' AND o.evicted_at IS NULL"
    )) > 0
}

fn change(server: &Server, sql: &str) {
    assert!(server.database().execute(sql, []).unwrap() > 0, "{sql}");
}

#[test]
fn a_book_never_opened_is_refused_while_the_library_is_away_and_the_next_one_is_ready() {
    let server = holding(&[("Road", 3), ("Harbour", 1)]);
    let [first, second, third, never] = ["Road", "Road 2", "Road 3", "Harbour"].map(|name| book(&server, name));
    let edition = opens(&server, READER, &first);
    server.until("the next book is prepared", || kept(&server, &second));
    assert!(!kept(&server, &third), "only the next one");

    server.kavita.go_away(true);
    assert_eq!(opens(&server, READER, &first), edition);
    let manifest = server.get(READER, &format!("editions/{edition}/manifest"));
    let block = manifest["blocks"][0]["id"].as_str().unwrap();
    let text = server.get(READER, &format!("editions/{edition}/blocks/{block}"));
    assert!(text["text"].as_str().is_some_and(|words| !words.is_empty()), "{text}");
    opens(&server, READER, &second);
    for closed in [&third, &never] {
        assert_eq!(refusal(&prepare(&server, READER, closed)), library_is_away());
    }
    for not_theirs in [&first, &second, &never] {
        assert_eq!(
            refusal(&prepare(&server, OTHER, not_theirs)),
            library_is_away(),
            "someone else's copy opens nothing"
        );
    }

    server.kavita.go_away(false);
    opens(&server, READER, &never);
}

#[test]
fn signing_out_and_a_month_away_end_reading_without_the_library() {
    let mut server = holding(&[("Road", 1)]);
    let road = book(&server, "Road");
    let edition = opens(&server, READER, &road);
    let chapters = format!("editions/{edition}/chapters");
    server.kavita.go_away(true);
    opens(&server, READER, &road);

    assert!(server.act(READER, "auth/logout", &json!({})).status < 300);
    assert_eq!(prepare(&server, READER, &road).status, 401);
    assert_eq!(server.ask(READER, &chapters, "").status, 401);

    let account = json!({ "username": "reader-0", "password": PASSPHRASE });
    let signed_in = server.post("auth/wordperch", "", &account);
    assert_eq!(signed_in.status, 200, "{}", signed_in.json());
    server.readers[READER] = signed_in.session();
    assert_eq!(opens(&server, READER, &road), edition);
    assert_eq!(server.ask(READER, &chapters, "").status, 200);

    change(
        &server,
        &format!("UPDATE offline_access SET confirmed_at=confirmed_at-{A_MONTH}-60"),
    );
    assert_eq!(refusal(&prepare(&server, READER, &road)), library_is_away());
    assert_eq!(refusal(&server.ask(READER, &chapters, "")), library_is_away());
}

#[test]
fn room_is_made_from_books_nobody_is_reading() {
    let server = holding(&[("Reading", 1), ("Left", 1), ("Lamp", 1)]);
    let [reading, left, lamp] = ["Reading", "Left", "Lamp"].map(|name| book(&server, name));
    let edition = opens(&server, OTHER, &reading);
    opens(&server, READER, &left);
    change(
        &server,
        &format!(
            "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision)
             SELECT a.principal_id,'{edition}',r.href,9,1 FROM offline_access a, reading_resource r
             WHERE a.work_id='{reading}' AND r.edition_id='{edition}' LIMIT 1"
        ),
    );
    server.until("both are kept", || kept(&server, &reading) && kept(&server, &left));
    change(
        &server,
        &format!("UPDATE offline_original SET last_read_at=1, bytes={TOO_BIG}"),
    );

    opens(&server, READER, &lamp);
    server.until("room is made", || !kept(&server, &left));
    assert!(kept(&server, &reading), "another reader is in the middle of it");
    assert!(kept(&server, &lamp), "it was opened just now");

    server.kavita.go_away(true);
    assert_eq!(refusal(&prepare(&server, READER, &left)), library_is_away());
    assert_eq!(opens(&server, OTHER, &reading), edition);
    server.kavita.go_away(false);
    opens(&server, READER, &left);
    assert!(kept(&server, &left));
}

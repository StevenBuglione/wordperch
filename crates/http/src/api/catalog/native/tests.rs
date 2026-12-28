use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_testkit::book;

use crate::api::catalog::scheduled::tests::Shelves;
use crate::api::signed_in::tests::{From, ORIGIN};
use crate::api::tv::live::APART;

use super::{Cache, EVERY, SOON, State, arrived, go_on, scan, scanned};

const PHONE: From<'static> = From::App("phone", "Phone");
fn arrive(shelves: &Shelves, books: usize) {
    let store = shelves.house.server.store().unwrap();
    store
        .write(|tx| {
            for n in 0..books {
                tx.execute(
                    "INSERT INTO folder_entry(id,connection_id,path,stamp,digest,metadata,added_at,changed_at)
                     SELECT ?1,connection_id,?1,stamp,?1,json_set(metadata,'$.title',?2),added_at,changed_at
                     FROM folder_entry WHERE path='book.epub'",
                    (format!("{n:032x}"), format!("Harbour {n}")),
                )?;
            }
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
}

async fn listed(shelves: &Shelves, who: &str) -> Value {
    let reply = shelves
        .house
        .call("GET", "books?query=ellison&sort=title", who, Value::Null)
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["total"].clone()
}

#[tokio::test]
async fn new_books_are_in_the_list_before_anyone_asks_for_it() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    let bea = shelves.house.enroll("bea", From::App("other", "Other")).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    shelves.house.call("GET", "me", &bea, Value::Null).await;
    arrive(&shelves, 40);
    arrived(&shelves.house.server).await;
    shelves.house.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(listed(&shelves, &ada).await, 41, "nothing is left to store");
    assert_eq!(listed(&shelves, &bea).await, 41, "nor for a reader who never asked");
    shelves.house.db.execute_batch("ROLLBACK").unwrap();
}

#[tokio::test]
async fn the_list_so_far_is_shown_while_new_books_are_stored() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 40);
    shelves.house.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let server = Arc::clone(&shelves.house.server);
    let storing = tokio::spawn(async move { arrived(&server).await });
    while !shelves.house.server.folders.is_listing() {
        tokio::task::yield_now().await;
    }
    assert_eq!(listed(&shelves, &ada).await, 1);
    assert!(!storing.is_finished(), "the new books still wait for the writer");
    shelves.house.db.execute_batch("ROLLBACK").unwrap();
    storing.await.unwrap();
    assert_eq!(listed(&shelves, &ada).await, 41);
}

#[tokio::test]
async fn the_scan_an_owner_asks_for_answers_before_its_books_are_stored() {
    let shelves = Shelves::new();
    let attic = shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    let folder = shelves.house.server.library_files().root.join("Attic");
    let about = "<dc:title>Harbour Lights</dc:title><dc:creator>Mara Ellison</dc:creator>";
    std::fs::write(folder.join("new.epub"), book::epub(about, "The lamp is lit.")).unwrap();
    let turn = shelves.house.server.folders.one_at_a_time().await;
    let scan = format!("admin/libraries/{attic}/scan");
    let report = shelves
        .house
        .call("POST", &scan, &shelves.house.owner, Value::Null)
        .await;
    assert_eq!(
        (report.status, &report.body["indexed"]),
        (200, &1.into()),
        "{}",
        report.body
    );
    let asking = listed(&shelves, &ada);
    drop(turn);
    assert_eq!(asking.await, 2, "a reader waits for the new book rather than miss it");
}

async fn mark(shelves: &Shelves, who: &str) -> Value {
    let now = shelves.house.call("GET", "devices/now", who, Value::Null).await;
    assert_eq!(now.status, 200, "{}", now.body);
    now.body["changed"].clone()
}

async fn hears(shelves: &Shelves, who: &str, before: &Value) -> Value {
    for _ in 0..100 {
        let now = mark(shelves, who).await;
        if now != *before {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing was told after {before}");
}

fn put(shelves: &Shelves, title: &str) {
    let folder = shelves.house.server.library_files().root.join("Attic");
    let about = format!("<dc:title>{title}</dc:title><dc:creator>Mara Ellison</dc:creator>");
    std::fs::write(folder.join(format!("{title}.epub")), book::epub(&about, title)).unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_large_import_is_told_every_few_seconds_and_once_for_certain_at_its_end() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    let told = async || {
        let mark = mark(&shelves, &ada).await;
        let shelf = mark.as_str().unwrap().rsplit('-').nth(1).unwrap();
        shelf.parse::<usize>().unwrap()
    };
    let before = told().await;
    let begun = tokio::time::Instant::now();
    for round in 0..30 {
        put(&shelves, &format!("Harbour {round}"));
        assert_eq!(scan(&shelves.house.server).await, EVERY);
        tokio::time::sleep(SOON).await;
    }
    let during = told().await - before;
    let most = usize::try_from(begun.elapsed().as_secs() / APART.as_secs()).unwrap() + 1;
    assert!((2..=most).contains(&during), "{during} of 30 rounds were told");

    tokio::time::sleep(APART * 2).await;
    put(&shelves, "Harbour Lights");
    scan(&shelves.house.server).await;
    put(&shelves, "Harbour Bells");
    scan(&shelves.house.server).await;
    let last = told().await;
    tokio::time::sleep(APART).await;
    assert_eq!(told().await, last + 1, "the end is always told");
    assert_eq!(listed(&shelves, &ada).await, 33);
    tokio::time::sleep(APART * 12).await;
    assert_eq!(told().await, last + 1, "and only once");
}

#[tokio::test(start_paused = true)]
async fn a_book_put_in_a_folder_is_told_to_open_pages_once_it_can_be_listed() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    scan(&shelves.house.server).await;
    let before = mark(&shelves, &ada).await;
    scan(&shelves.house.server).await;
    assert_eq!(mark(&shelves, &ada).await, before, "nothing came");
    let folder = shelves.house.server.library_files().root.join("Attic");
    let about = "<dc:title>Harbour Lights</dc:title><dc:creator>Mara Ellison</dc:creator>";
    std::fs::write(folder.join("new.epub"), book::epub(about, "The lamp is lit.")).unwrap();
    scan(&shelves.house.server).await;
    let came = hears(&shelves, &ada, &before).await;
    assert_eq!(listed(&shelves, &ada).await, 2);
    std::fs::rename(folder.join("new.epub"), shelves.house.state().join("away.epub")).unwrap();
    scan(&shelves.house.server).await;
    hears(&shelves, &ada, &came).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
}

#[tokio::test]
async fn the_first_library_an_admin_adds_is_told_to_someone_who_had_none() {
    let shelves = Shelves::new();
    let ada = shelves.house.enroll("ada", PHONE).await;
    let before = mark(&shelves, &ada).await;
    let me = async || shelves.house.call("GET", "me", &ada, Value::Null).await.body;
    assert_eq!(me().await["libraryAvailable"], false);
    std::fs::create_dir_all(shelves.house.server.library_files().root.join("Attic")).unwrap();
    let new = serde_json::json!({ "provider": "folder", "name": "Attic", "location": "Attic" });
    let owner = &shelves.house.owner;
    let added = shelves.house.call("POST", "admin/libraries", owner, new).await;
    assert_eq!(added.status, 201, "{}", added.body);
    let library = mark(&shelves, &ada).await;
    assert_ne!(library, before);
    assert!(me().await.get("libraryAvailable").is_none());
    put(&shelves, "Harbour Lights");
    scan(&shelves.house.server).await;
    hears(&shelves, &ada, &library).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
}

#[tokio::test]
async fn a_library_taken_away_is_told_to_everyone() {
    let shelves = Shelves::new();
    let attic = shelves.library("Attic", "A Fennel Morning", None);
    shelves.library("Cellar", "Harbour Lights", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    let before = mark(&shelves, &ada).await;
    let path = format!("admin/libraries/{attic}");
    let owner = &shelves.house.owner;
    let removed = shelves.house.call("DELETE", &path, owner, Value::Null).await;
    assert_eq!(removed.status, 200, "{}", removed.body);
    assert_ne!(mark(&shelves, &ada).await, before);
}

#[tokio::test]
async fn a_place_is_saved_between_the_parts_of_a_long_store() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 1500);
    let server = Arc::clone(&shelves.house.server);
    let storing = tokio::spawn(async move { arrived(&server).await });
    let mut between = 0;
    while !storing.is_finished() {
        let writes = shelves.house.server.db(|store| {
            store.write(|tx| Ok(tx.query_row("SELECT count(*) FROM catalog_book", [], |row| row.get::<_, i64>(0))?))
        });
        let stored = writes.await.unwrap();
        between += i32::from((2..1500).contains(&stored));
    }
    storing.await.unwrap();
    assert!(
        between > 1,
        "another write got its turn {between} times while the books were stored"
    );
    assert_eq!(listed(&shelves, &ada).await, 1501);
}

fn pages_allowed(shelves: &Shelves, more: Option<i64>) {
    let store = shelves.house.server.store().unwrap();
    store
        .write(|tx| {
            let used: i64 = tx.query_row("PRAGMA page_count", [], |row| row.get(0))?;
            let limit = more.map_or(1_000_000_000, |more| used + more);
            tx.query_row(&format!("PRAGMA max_page_count={limit}"), [], |_| Ok(()))?;
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
}

fn stored(shelves: &Shelves) -> (i64, i64) {
    let count = |sql: &str| shelves.house.db.query_row(sql, [], |row| row.get(0)).unwrap();
    (
        count("SELECT count(*) FROM catalog_book"),
        count(
            "SELECT count(*) FROM catalog_series s WHERE s.detail_changed_at IS NOT NULL
             AND s.book_count<>(SELECT count(*) FROM catalog_book b
                 WHERE b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id)",
        ),
    )
}

#[tokio::test]
async fn a_store_that_runs_out_of_room_goes_on_by_itself_later() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 1500);
    pages_allowed(&shelves, Some(700));
    let storing = arrived(&shelves.house.server);
    tokio::time::timeout(Duration::from_secs(60), storing).await.unwrap();
    let (part, wrong) = stored(&shelves);
    assert!((2..1501).contains(&part), "{part} books fitted");
    assert_eq!(wrong, 0, "what is stored is whole");
    assert_eq!(listed(&shelves, &ada).await, part, "the list shows what is stored");
    pages_allowed(&shelves, None);
    go_on(&shelves.house.server).await;
    assert_eq!(stored(&shelves), (1501, 0));
    shelves.house.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(listed(&shelves, &ada).await, 1501, "nothing is left to store");
    shelves.house.db.execute_batch("ROLLBACK").unwrap();
}

#[tokio::test]
async fn a_first_request_without_room_still_shows_books() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    arrive(&shelves, 1500);
    pages_allowed(&shelves, Some(700));
    for _ in 0..2 {
        let reply = shelves.house.call("GET", "books?sort=title", &ada, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert!(reply.body["books"].as_array().unwrap().len() > 1, "{}", reply.body);
    }
    assert!(stored(&shelves).0 < 1501, "{:?} fitted", stored(&shelves));
    pages_allowed(&shelves, None);
    go_on(&shelves.house.server).await;
    assert_eq!(listed(&shelves, &ada).await, 1501);
}

#[tokio::test]
async fn a_store_waits_only_so_long_for_a_locked_database() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 40);
    shelves.house.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let storing = arrived(&shelves.house.server);
    tokio::time::timeout(Duration::from_secs(60), storing).await.unwrap();
    assert!(!shelves.house.server.folders.is_listing(), "nobody is kept waiting");
    shelves.house.db.execute_batch("ROLLBACK").unwrap();
    go_on(&shelves.house.server).await;
    assert_eq!(stored(&shelves), (41, 0));
}

#[tokio::test]
async fn the_next_scan_stores_what_the_one_before_could_not() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    let folder = shelves.house.server.library_files().root.join("Attic");
    let about = "<dc:title>Harbour Lights</dc:title><dc:creator>Mara Ellison</dc:creator>";
    std::fs::write(folder.join("new.epub"), book::epub(about, "The lamp is lit.")).unwrap();
    let database = &shelves.house.db;
    database
        .execute_batch("CREATE TRIGGER refuse BEFORE INSERT ON catalog_book BEGIN SELECT RAISE(ABORT, 'no room'); END")
        .unwrap();
    scan(&shelves.house.server).await;
    assert_eq!(stored(&shelves), (1, 0));
    database.execute_batch("DROP TRIGGER refuse").unwrap();
    scan(&shelves.house.server).await;
    assert_eq!(stored(&shelves), (2, 0));
}

async fn saves_a_place(shelves: &Shelves, cookie: &str, edition: &str, turn: usize) {
    let sent = Request::builder()
        .method("PUT")
        .uri(format!("/api/v2/editions/{edition}/progress"))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .header("WordPerch-Reader", shelves.id("ada"))
        .header("Idempotency-Key", format!("a-place-while-storing-{turn}"));
    let sent = if turn == 0 {
        sent.header(header::IF_NONE_MATCH, "*")
    } else {
        sent.header(header::IF_MATCH, format!("\"{turn}\""))
    };
    let body = Body::from(json!({ "href": "one.xhtml", "offset": turn }).to_string());
    let saving = shelves.house.send(sent.body(body).unwrap());
    let saved = tokio::time::timeout(Duration::from_secs(20), saving)
        .await
        .expect("a place never waits for new books");
    assert_eq!(saved.status, 200, "{}", saved.body);
}

#[tokio::test]
async fn the_rounds_of_a_scan_store_nothing_beside_the_next_round_and_never_hold_a_place() {
    let shelves = Shelves::new();
    let attic = shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    let fennel = shelves.called(&ada, "A Fennel Morning").await;
    let edition = shelves.prepares(&ada, &fennel).await.body["editionId"].clone();
    let edition = edition.as_str().unwrap();
    let folder = shelves.house.server.library_files().root.join("Attic");
    for n in 0..600 {
        let about = format!("<dc:title>Harbour {n}</dc:title><dc:creator>Mara Ellison</dc:creator>");
        std::fs::write(folder.join(format!("{n}.epub")), book::epub(&about, "The lamp is lit.")).unwrap();
    }
    let turn = shelves.house.server.folders.one_at_a_time().await;
    let scan = format!("admin/libraries/{attic}/scan");
    let mut rounds = 0;
    loop {
        let round = shelves.house.call("POST", &scan, &shelves.house.owner, Value::Null);
        let round = tokio::time::timeout(Duration::from_secs(60), round).await.unwrap();
        assert_eq!(round.status, 200, "{}", round.body);
        saves_a_place(&shelves, &ada, edition, rounds).await;
        assert_eq!(stored(&shelves).0, 1);
        rounds += 1;
        if round.body["remaining"] == 0 {
            break;
        }
        assert_eq!(
            listed(&shelves, &ada).await,
            1,
            "the list so far needs no turn between two rounds"
        );
    }
    assert_eq!(rounds, 3);
    let asking = listed(&shelves, &ada);
    drop(turn);
    assert_eq!(asking.await, 601);
}

#[tokio::test]
async fn a_long_scan_stores_in_its_own_turn_after_every_eighth_round() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 40);
    for round in 1..=8 {
        assert_eq!(stored(&shelves).0, 1, "before round {round}");
        shelves.house.server.folders.round_begins();
        scanned(&shelves.house.server, true, false).await;
    }
    assert_eq!(stored(&shelves), (41, 0));
}

#[tokio::test]
async fn a_scan_nobody_goes_on_with_is_stored_all_the_same() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 40);
    scanned(&shelves.house.server, true, false).await;
    assert_eq!(stored(&shelves).0, 1);
    let waiting = async {
        while listed(&shelves, &ada).await != 41 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), waiting).await.unwrap();
}

#[test]
fn a_list_made_before_a_change_is_not_kept() {
    let held = Cache::default();
    let begun = held.round();
    held.keep(begun, "ada", &[], "one", State::Current);
    assert_eq!(held.current("ada", &[]), Some("one"));
    held.outdate();
    assert_eq!((held.current("ada", &[]), held.any("ada", &[])), (None, Some("one")));
    held.keep(begun, "ada", &[], "late", State::Current);
    assert_eq!(held.any("ada", &[]), Some("one"));
    held.forget_outdated();
    assert_eq!(held.any("ada", &[]), None, "nobody renewed it");
    held.keep(held.round(), "ada", &[], "partly", State::Unstored);
    assert_eq!((held.current("ada", &[]), held.any("ada", &[])), (None, Some("partly")));
    held.forget_outdated();
    assert_eq!(
        held.any("ada", &[]),
        Some("partly"),
        "it is shown until the rest is stored"
    );
    held.keep(held.round(), "ada", &[], "so far", State::Current);
    held.keep_for_books_only();
    held.outdate();
    assert_eq!(
        (held.any("ada", &[]), held.for_a_book("ada", &[])),
        (None, Some("so far"))
    );
    held.forget_outdated();
    assert_eq!(held.for_a_book("ada", &[]), None);
    held.clear();
    held.keep(begun, "ada", &[], "late", State::Current);
    assert_eq!(held.any("ada", &[]), None);
    held.keep(held.round(), "ada", &[], "two", State::Current);
    assert_eq!(held.current("ada", &[]), Some("two"));
}

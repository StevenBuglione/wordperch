use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_content::cover::{Checked, Verdict};
use wordperch_content::helper::{Helper, JobResult, Limits, Reply};
use wordperch_folders_api::Folders as _;
use wordperch_library_api::cover_checks::{CoverChecks as _, Due, Seen, judged_anew};
use wordperch_library_api::members::Members as _;
use wordperch_store::{Error, now};

use super::linked::Linked;
use super::stocked::{PLAIN, Stocked, Volume};
use crate::api::{catalog_sync, cover_checks, jobs};
use crate::{Services, Tested};

const ORCHARD: &[u8] = include_bytes!("../../../../../../tests/fixtures/ebooks/orchard.epub");

fn answering(folder: &std::path::Path, reply: &Reply) -> Helper {
    let program = folder.join("helper");
    let said = serde_json::to_string(reply).unwrap();
    fs::write(&program, format!("#!/bin/sh\nread -r _\nprintf '%s' '{said}'\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Helper::new(program, Limits::default())
}

fn found(verdict: Verdict) -> Reply {
    let print = vec![7; 4];
    Reply::Done {
        result: JobResult::Cover(Checked { verdict, print }),
    }
}

async fn listed(ada: &Linked) {
    let server = &ada.house.server;
    jobs::recover(server).await;
    catalog_sync::spawn(server);
    cover_checks::spawn(server);
    let books = ada.house.call("GET", "books", &ada.cookie, Value::Null).await;
    assert_eq!(books.status, 200, "{}", books.body);
}

async fn checked(ada: &Linked) {
    listed(ada).await;
    ended(ada, 1).await;
}

async fn ended(ada: &Linked, runs: i64) {
    let done = "SELECT count(*) FROM server_job WHERE kind='cover_check' AND state='done'";
    for _ in 0..300 {
        if ada.house.count(done) >= runs {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let jobs: Vec<(String, String, Option<String>)> = ada
        .house
        .db
        .prepare("SELECT kind||' '||subject, state, failure FROM server_job")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    panic!("the covers were not checked {runs} times: {jobs:?}");
}

async fn states(ada: &Linked, path: &str) -> Vec<Value> {
    let reply = ada.house.call("GET", path, &ada.cookie, Value::Null).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.body);
    let books = reply.body["books"].as_array().unwrap();
    books.iter().map(|book| book["coverState"].clone()).collect()
}

#[tokio::test]
async fn a_sync_checks_every_cover_once_and_a_reader_brings_theirs_back() {
    let folder = tempfile::tempdir().unwrap();
    let ada = Linked::checked_by(Some(answering(folder.path(), &found(Verdict::Blank)))).await;
    assert_eq!(states(&ada, "books").await, [Value::Null, Value::Null, Value::Null]);
    checked(&ada).await;
    let kept = "SELECT count(*) FROM cover_check WHERE verdict='blank'";
    assert_eq!(ada.house.count(kept), ada.synced());
    for path in ["home", "books"] {
        let states = states(&ada, path).await;
        assert!(states.iter().all(|state| state == "replaced"), "{path}: {states:?}");
        assert!(states.len() > 2, "{path}: {states:?}");
    }

    let book = ada.id_of("books", "The Lantern").await;
    let path = format!("me/books/{book}/cover");
    for (original, state) in [(true, "original"), (true, "original"), (false, "replaced")] {
        let saved = ada
            .house
            .call("PUT", &path, &ada.cookie, json!({"original": original}))
            .await;
        assert_eq!(saved.status, 204, "{}", saved.body);
        let detail = ada
            .house
            .call("GET", &format!("books/{book}/detail"), &ada.cookie, Value::Null)
            .await;
        assert_eq!(detail.body["book"]["coverState"], state, "{}", detail.body);
        let alone = ada
            .house
            .call("GET", &format!("books/{book}"), &ada.cookie, Value::Null)
            .await;
        assert_eq!(alone.body["coverState"], state, "{}", alone.body);
    }
    for (body, status) in [(json!({}), 400), (json!({"original": "yes"}), 400)] {
        let refused = ada.house.call("PUT", &path, &ada.cookie, body).await;
        assert_eq!(refused.status, status, "{}", refused.body);
    }
    let unknown = ada
        .house
        .call("PUT", "me/books/unknown/cover", &ada.cookie, json!({"original": true}))
        .await;
    assert_eq!(unknown.status, 404, "{}", unknown.body);
}

fn three_strangers() -> [Volume<'static>; 3] {
    [
        ("birch", (1, "Birch"), &[(1, "Mae Linden")]),
        ("cedar", (2, "Cedar"), &[(2, "Owen Beck")]),
        ("maple", (3, "Maple"), &[(3, "Ada Wren")]),
    ]
    .map(|(id, series, writers)| Volume {
        id,
        series,
        writers,
        ..PLAIN
    })
}

fn seen_as(db: &rusqlite::Connection, copy: &str, digest: u8, print: Option<Vec<u8>>) -> rusqlite::Result<()> {
    let due = Due {
        copy: copy.into(),
        series: String::new(),
        chapter: String::new(),
        changed: String::new(),
    };
    let checked = print.map(|print| Checked {
        verdict: Verdict::Cover,
        print,
    });
    let digest = vec![digest];
    let seen = Seen { digest, checked };
    <Tested as Services>::LibraryCoverChecks::keep(db, &due, Some(&seen), now())
}

#[tokio::test]
async fn a_cover_replaced_during_the_comparison_keeps_nothing_from_it() {
    let volumes = three_strangers();
    let stocked = Stocked::with(&volumes).await;
    let server = &stocked.linked.house.server;
    let store = server.store().unwrap();
    let keep = |copy: &str, digest: u8, shade: u8| {
        store
            .write(|tx| Ok::<_, Error>(seen_as(tx, copy, digest, Some(vec![shade; 48]))?))
            .unwrap();
    };
    for (at, volume) in (0..).zip(&volumes) {
        keep(volume.id, at, 7);
    }
    let judged = cover_checks::judged(server, judged_anew).await.unwrap();
    assert_eq!(judged.len(), 3);
    keep("cedar", 10, 200);
    cover_checks::keep_judged(server, judged).await.unwrap();
    let shown = || states(&stocked.linked, "books?sort=title");
    let replaced = || json!("replaced");
    assert_eq!(shown().await, [replaced(), Value::Null, replaced()]);
    cover_checks::compare(server).await.unwrap();
    assert_eq!(shown().await, [Value::Null, Value::Null, Value::Null]);
}

#[tokio::test]
async fn a_save_ends_while_the_covers_are_still_compared() {
    const GIVEN_UP: Duration = Duration::from_mins(1);
    let volumes = three_strangers();
    let stocked = Stocked::with(&volumes).await;
    let server = &stocked.linked.house.server;
    let store = server.store().unwrap();
    store
        .write(|tx| {
            for (at, volume) in (0..).zip(&volumes) {
                seen_as(tx, volume.id, at, Some(vec![7; 48]))?;
            }
            Ok::<_, Error>(())
        })
        .unwrap();
    let saving = Arc::clone(&store);
    cover_checks::compare_by(server, move |printed| {
        let (saved, ended) = mpsc::channel();
        thread::spawn(move || {
            saving
                .write(|tx| Ok::<_, Error>(seen_as(tx, "cedar", 10, Some(vec![200; 48]))?))
                .unwrap();
            saved.send(()).unwrap();
        });
        ended
            .recv_timeout(GIVEN_UP)
            .expect("the comparison kept a save waiting");
        judged_anew(printed)
    })
    .await
    .unwrap();
    let replaced = || json!("replaced");
    let shown = states(&stocked.linked, "books?sort=title").await;
    assert_eq!(shown, [replaced(), Value::Null, replaced()]);
}

#[tokio::test]
async fn a_borrowed_cover_stays_replaced_until_a_check_has_compared_the_new_one() {
    let volumes = three_strangers();
    let stocked = Stocked::with(&volumes).await;
    let server = &stocked.linked.house.server;
    let store = server.store().unwrap();
    let keep = |copy: &str, digest: u8, print: Option<u8>| {
        store
            .write(|tx| Ok::<_, Error>(seen_as(tx, copy, digest, print.map(|shade| vec![shade; 48]))?))
            .unwrap();
    };
    let compare = async || {
        let judged = cover_checks::judged(server, judged_anew).await.unwrap();
        let many = judged.len();
        cover_checks::keep_judged(server, judged).await.unwrap();
        many
    };
    let replaced = || json!("replaced");
    let all = || [replaced(), replaced(), replaced()];
    let shown = || states(&stocked.linked, "books?sort=title");
    for (at, volume) in (0..).zip(&volumes) {
        keep(volume.id, at, Some(7));
    }
    assert_eq!(compare().await, 3);
    assert_eq!(shown().await, all());

    keep("birch", 10, Some(7));
    assert_eq!(shown().await, all(), "the same picture in another file");
    keep("cedar", 11, Some(200));
    assert_eq!(shown().await, all(), "nobody has compared the new cover yet");
    assert_eq!(compare().await, 3);
    assert_eq!(shown().await, [Value::Null, Value::Null, Value::Null]);

    keep("cedar", 12, Some(7));
    assert_eq!(compare().await, 3);
    keep("cedar", 13, None);
    assert_eq!(shown().await, [replaced(), Value::Null, replaced()]);
}

#[tokio::test]
async fn a_cover_nobody_can_read_as_a_picture_stays() {
    let folder = tempfile::tempdir().unwrap();
    let failed = Reply::Failed {
        code: "invalid_cover".into(),
    };
    let ada = Linked::checked_by(Some(answering(folder.path(), &failed))).await;
    checked(&ada).await;
    assert_eq!(ada.house.count("SELECT count(*) FROM cover_check"), ada.synced());
    assert!(states(&ada, "books").await.iter().all(Value::is_null));
}

#[tokio::test]
async fn a_check_that_cannot_look_at_covers_fails_and_judges_none() {
    let folder = tempfile::tempdir().unwrap();
    let missing = Helper::new(folder.path().join("missing"), Limits::default());
    let ada = Linked::checked_by(Some(missing)).await;
    listed(&ada).await;
    let failed = "SELECT count(*) FROM server_job WHERE kind='cover_check' AND state='failed'
                  AND failure='unexpected_error'";
    for _ in 0..300 {
        if ada.house.count(failed) == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(ada.house.count(failed), 1);
    assert_eq!(ada.house.count("SELECT count(*) FROM cover_check"), 0);
    assert!(states(&ada, "books").await.iter().all(Value::is_null));
}

#[tokio::test]
async fn a_book_added_to_a_folder_is_checked_too() {
    let programs = tempfile::tempdir().unwrap();
    let ada = Linked::checked_by(Some(answering(programs.path(), &found(Verdict::Cover)))).await;
    let store = ada.house.server.store().unwrap();
    let files = ada.house.server.library_files();
    let root = &files.root;
    fs::create_dir_all(root.join("Attic")).unwrap();
    fs::write(root.join("Attic/orchard.epub"), ORCHARD).unwrap();
    let connection = store
        .write(|tx| <Tested as Services>::LibraryMembers::register(tx, "Attic", "Attic", "folder", now()))
        .unwrap();
    let job = files.job(&connection);
    store
        .write(|tx| <Tested as Services>::Folders::connect(tx, job, "Attic", false))
        .unwrap();
    let scanned = <Tested as Services>::Folders::scan(&store, job, 10, now()).unwrap();
    assert_eq!(scanned.indexed, 1);
    checked(&ada).await;
    ended(&ada, 2).await;
    let own = "SELECT count(*) FROM server_job WHERE kind='cover_check' AND state='done'
               AND subject LIKE 'native-folders/%'";
    assert_eq!(ada.house.count(own), 1, "the folders have a check of their own");
    let without = "SELECT count(*) FROM cover_check c JOIN library_copy l ON l.id=c.copy_id
                   WHERE l.connection_id='native-folders' AND c.verdict='none'";
    assert_eq!(ada.house.count(without), 1, "the orchard has no cover");
}

#[tokio::test]
async fn neither_the_check_nor_a_readers_choice_changes_the_file() {
    let programs = tempfile::tempdir().unwrap();
    let ada = Linked::checked_by(Some(answering(programs.path(), &found(Verdict::Blank)))).await;
    let store = ada.house.server.store().unwrap();
    let files = ada.house.server.library_files();
    let file = files.root.join("Attic/tide.epub");
    let book =
        wordperch_testkit::book::illustrated("<dc:title>The Tide Table</dc:title>", "A gate stands in the river.");
    fs::create_dir_all(files.root.join("Attic")).unwrap();
    fs::write(&file, &book).unwrap();
    let written = fs::metadata(&file).unwrap().modified().unwrap();
    let connection = store
        .write(|tx| <Tested as Services>::LibraryMembers::register(tx, "Attic", "Attic", "folder", now()))
        .unwrap();
    let job = files.job(&connection);
    store
        .write(|tx| <Tested as Services>::Folders::connect(tx, job, "Attic", false))
        .unwrap();
    <Tested as Services>::Folders::scan(&store, job, 10, now()).unwrap();
    checked(&ada).await;
    ended(&ada, 2).await;
    let id = ada.id_of("books", "The Tide Table").await;
    let state = async || {
        let reply = ada
            .house
            .call("GET", &format!("books/{id}"), &ada.cookie, Value::Null)
            .await;
        reply.body["coverState"].clone()
    };
    assert_eq!(state().await, "replaced");
    for (original, shown) in [(true, "original"), (false, "replaced")] {
        let saved = ada
            .house
            .call(
                "PUT",
                &format!("me/books/{id}/cover"),
                &ada.cookie,
                json!({"original": original}),
            )
            .await;
        assert_eq!(saved.status, 204, "{}", saved.body);
        assert_eq!(state().await, shown);
        assert_eq!(fs::read(&file).unwrap(), book);
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), written);
    }
}

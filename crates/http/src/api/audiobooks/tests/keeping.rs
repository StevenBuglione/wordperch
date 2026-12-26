use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_core::zip;
use wordperch_store::now;
use wordperch_store::rusqlite::backup::Backup;

use super::shelving::{Shelf, text};
use crate::Tested;
use crate::api::export;
use crate::api::signed_in::tests::ORIGIN;

const KEPT: [&str; 4] = [
    "audiobook_place",
    "audiobook_place_receipt",
    "audiobook_music",
    "audiobook_music_on",
];

async fn begun() -> (Shelf, String) {
    let shelf = Shelf::new(None).await;
    let recording = shelf.only().await["recording"]["id"].as_str().unwrap().to_owned();
    shelf.listen(1, 30_000).await;
    let path = format!("me/books/{recording}/music");
    for choice in [
        json!({"on": true, "set": "none"}),
        json!({"set": "none", "edition": recording, "chapters": ["heard:1"]}),
    ] {
        let chosen = shelf.ask(&shelf.ann, "PUT", &path, choice).await;
        assert_eq!(chosen.status, 200, "{}", chosen.body);
    }
    for table in KEPT {
        assert_ne!(rows(&shelf, table), 0, "{table}");
    }
    (shelf, recording)
}

fn rows(shelf: &Shelf, table: &str) -> i64 {
    shelf.house.count(&format!("SELECT count(*) FROM {table}"))
}

async fn files(shelf: &Shelf, options: Value) -> Vec<(String, String)> {
    let me = shelf.get("me").await["id"].as_str().unwrap().to_owned();
    let options = serde_json::from_value(options).unwrap();
    let file = export::exported::<Tested>(&shelf.house.db, &me, "Ann", now(), &options).unwrap();
    zip::read(&file.bytes)
        .unwrap()
        .into_iter()
        .map(|(name, data)| (name, String::from_utf8(data).unwrap()))
        .collect()
}

fn named<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files.iter().find(|(file, _)| file == name).unwrap().1
}

async fn import(shelf: &Shelf, who: &str, archive: &str) -> Value {
    let sent = Request::builder()
        .method("POST")
        .uri("/api/v2/me/import")
        .header(header::ORIGIN, ORIGIN)
        .header(header::COOKIE, who)
        .header(header::CONTENT_LENGTH, archive.len())
        .body(Body::from(archive.to_owned()))
        .unwrap();
    let reply = shelf.house.send(sent).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body
}

#[tokio::test]
async fn an_export_carries_places_and_music_to_the_same_recording_on_another_server() {
    let (shelf, recording) = begun().await;
    let all = files(&shelf, json!({})).await;
    let csv = named(&all, "recordings.csv");
    assert!(
        csv.starts_with("book,read_by,file,time,saved\n\"The Tide\",\"N. Reader\",2,0:00:30,"),
        "{csv}"
    );
    assert!(named(&all, "README.txt").contains("recordings.csv"));
    let archive = named(&all, "wordperch.json");
    let kept: Value = serde_json::from_str(archive).unwrap();
    let [tide] = kept["recordings"].as_array().unwrap().as_slice() else {
        panic!("{kept}");
    };
    assert_eq!(
        (&tide["bookId"], &tide["audiobookId"]),
        (&shelf.only().await["id"], &json!(recording))
    );
    assert_eq!(
        (&tide["place"]["part"], &tide["place"]["atMs"]),
        (&json!(1), &json!(30_000))
    );
    let chapters: Vec<_> = tide["music"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["chapter"])
        .collect();
    assert_eq!(chapters, [&Value::Null, &json!(1)]);

    let other = Shelf::new(None).await;
    let there = other.only().await["recording"]["id"].as_str().unwrap().to_owned();
    assert_ne!(there, recording);
    let first = import(&other, &other.ann, archive).await;
    assert_eq!(
        (
            &first["places"],
            &first["music"],
            &first["alreadyHere"],
            &first["missingBooks"]
        ),
        (&json!(1), &json!(2), &json!(0), &json!([]))
    );
    assert_eq!(other.only().await["recording"]["percent"], json!(75));
    let music = other.get(&format!("me/books/{there}/music")).await;
    assert_eq!(
        (&music["book"]["kind"], &music["chapters"][0]["href"]),
        (&json!("none"), &json!("heard:1"))
    );
    let again = import(&other, &other.ann, archive).await;
    assert_eq!(
        (&again["places"], &again["music"], &again["alreadyHere"]),
        (&json!(0), &json!(0), &json!(3))
    );
}

#[tokio::test]
async fn one_books_export_has_only_its_own_recording() {
    let (shelf, _) = begun().await;
    let tide = shelf.only().await["id"].clone();
    for (book, kept) in [(tide, 1), (json!("another"), 0)] {
        let all = files(&shelf, json!({"format": "zip", "book": book})).await;
        let archive: Value = serde_json::from_str(named(&all, "wordperch.json")).unwrap();
        let recordings = archive["recordings"].as_array().map_or(0, Vec::len);
        assert_eq!(recordings, kept, "{book}");
        assert_eq!(all.iter().any(|(name, _)| name == "recordings.csv"), kept == 1);
    }
}

#[tokio::test]
async fn an_import_keeps_a_newer_place_and_names_a_recording_that_isnt_there() {
    let (shelf, _) = begun().await;
    let all = files(&shelf, json!({})).await;
    let archive = named(&all, "wordperch.json");
    shelf
        .house
        .db
        .execute("UPDATE audiobook_place SET at_ms=45000", [])
        .unwrap();
    let report = import(&shelf, &shelf.ann, archive).await;
    assert_eq!((&report["places"], &report["alreadyHere"]), (&json!(0), &json!(3)));
    assert_eq!(shelf.only().await["recording"]["leftMs"], json!(15_000));

    let mut elsewhere: Value = serde_json::from_str(archive).unwrap();
    let lost = &mut elsewhere["recordings"][0];
    lost["version"] = json!("other files");
    lost["audiobookId"] = json!("unknown");
    let report = import(&shelf, &shelf.bob, &elsewhere.to_string()).await;
    assert_eq!(
        (&report["places"], &report["music"], &report["missingBooks"]),
        (&json!(0), &json!(0), &json!(["The Tide"]))
    );
}

#[tokio::test]
async fn an_import_never_reaches_a_recording_its_reader_may_not_open() {
    let (shelf, _) = begun().await;
    let all = files(&shelf, json!({})).await;
    let open = shelf.library("Open");
    shelf
        .house
        .db
        .execute(
            "INSERT INTO reader_permission(principal_id,upload,metadata,libraries,updated_at)
             SELECT id,1,1,json_array(?),1 FROM library_reader WHERE name='bob'",
            [&open],
        )
        .unwrap();
    let before = rows(&shelf, "audiobook_place");
    let report = import(&shelf, &shelf.bob, named(&all, "wordperch.json")).await;
    assert_eq!(
        (&report["places"], &report["missingBooks"]),
        (&json!(0), &json!(["The Tide"]))
    );
    assert_eq!(rows(&shelf, "audiobook_place"), before);
}

#[tokio::test]
async fn a_reader_who_leaves_takes_their_places_and_music_along() {
    let (shelf, _) = begun().await;
    let left = shelf.ask(&shelf.ann, "DELETE", "me", Value::Null).await;
    assert_eq!(left.status, 204, "{}", left.body);
    for table in KEPT {
        assert_eq!(rows(&shelf, table), 0, "{table}");
    }
    assert_eq!(rows(&shelf, "audiobook"), 1);
}

#[tokio::test]
async fn a_removed_library_leaves_no_recordings_places_or_music() {
    let (shelf, _) = begun().await;
    let open = shelf.library("Open");
    shelf.put_in("Open", "orchard.epub", &text("The Orchard", ""));
    shelf.scan_one(&open).await;
    let path = format!("admin/libraries/{}", shelf.library);
    let removed = shelf.ask(&shelf.house.owner, "DELETE", &path, Value::Null).await;
    assert_eq!(removed.status, 200, "{}", removed.body);
    for table in KEPT.into_iter().chain(["audiobook", "audiobook_recording"]) {
        assert_eq!(rows(&shelf, table), 0, "{table}");
    }
    assert_eq!(shelf.only().await["title"], json!("The Orchard"));
    assert_eq!(shelf.get("home").await["reading"], json!([]));
}

async fn listening(shelf: &Shelf) -> (Value, Value) {
    let books = shelf.get("books").await;
    let shown = |book: &Value| book["recording"].is_object();
    let recorded = books["books"].as_array().unwrap().iter().filter(|book| shown(book));
    (books["counts"]["listening"].clone(), json!(recorded.count()))
}

#[tokio::test]
async fn the_shelf_knows_at_once_when_the_first_recording_comes_and_the_last_one_goes() {
    let mut shelf = Shelf::new(None).await;
    let (none, one) = ((Value::Null, json!(0)), (json!(1), json!(1)));
    let open = shelf.library("Open");
    shelf.put_in("Open", "orchard.epub", &text("The Orchard", ""));
    shelf.scan_one(&open).await;
    assert_eq!(listening(&shelf).await, one);

    let earlier = tempfile::tempdir().unwrap();
    let kept = earlier.path().join("earlier.sqlite3");
    let copied = shelf.house.db.execute("VACUUM INTO ?", [kept.to_str().unwrap()]);
    copied.unwrap();

    let tide = shelf.house.server.library_files().root.join("Shelf/Tide");
    let away = shelf.house.state().join("away");
    std::fs::rename(&tide, &away).unwrap();
    shelf.scan().await;
    assert_eq!(listening(&shelf).await, none);
    std::fs::rename(&away, &tide).unwrap();
    shelf.scan().await;
    assert_eq!(listening(&shelf).await, one);

    let path = format!("admin/libraries/{}", shelf.library);
    let removed = shelf.ask(&shelf.house.owner, "DELETE", &path, Value::Null).await;
    assert_eq!(removed.status, 200, "{}", removed.body);
    assert_eq!(listening(&shelf).await, none);

    let backup = wordperch_store::Connection::open(&kept).unwrap();
    let restored = Backup::new(&backup, &mut shelf.house.db).unwrap();
    restored
        .run_to_completion(1_000, std::time::Duration::from_millis(5), None)
        .unwrap();
    drop(restored);
    assert_eq!(listening(&shelf).await, one);
}

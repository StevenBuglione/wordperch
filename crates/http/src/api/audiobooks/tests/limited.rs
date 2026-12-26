use axum::body::Body;
use axum::http::{Request, header};
use serde_json::json;

use super::shelving::{ISBN, Shelf, text};
use crate::api::signed_in::tests::{ORIGIN, Reply};

const EVERY_SCOPE: [&str; 4] = ["library:read", "notes:read", "notes:write", "progress:read"];

impl Shelf {
    async fn key(&self, libraries: Option<&[&str]>) -> String {
        let mut asked = json!({ "label": "Script", "scopes": EVERY_SCOPE });
        if let Some(libraries) = libraries {
            asked["libraries"] = json!(libraries);
        }
        let made = self.ask(&self.ann, "POST", "me/keys", asked).await;
        assert_eq!(made.status, 201, "{}", made.body);
        made.body["secret"].as_str().unwrap().to_owned()
    }

    async fn by_key(&self, key: &str, method: &str, path: &str) -> Reply {
        let sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {key}"))
            .body(Body::from("{}"))
            .unwrap();
        self.house.send(sent).await
    }

    async fn heard_beside_an_open_library() -> (Self, String) {
        let shelf = Self::new(Some(ISBN)).await;
        shelf.listen(1, 30_000).await;
        let open = shelf.library("Open");
        let isbn = format!(r#"<dc:identifier opf:scheme="ISBN">{ISBN}</dc:identifier>"#);
        shelf.put_in("Open", "orchard.epub", &text("The Orchard", &isbn));
        shelf.scan_one(&open).await;
        (shelf, open)
    }
}

#[tokio::test]
async fn a_limited_key_gets_nothing_of_a_recording_outside_its_libraries() {
    let (shelf, open) = Shelf::heard_beside_an_open_library().await;
    let both = shelf.only().await;
    let book = both["id"].as_str().unwrap();
    let recording = both["recording"]["id"].as_str().unwrap();
    let (kept_out, inside) = (
        shelf.key(Some(&[&open])).await,
        shelf.key(Some(&[&shelf.library])).await,
    );
    let everything = shelf.key(None).await;
    let paths = [
        "books".to_owned(),
        "home".to_owned(),
        "search?query=orchard".to_owned(),
        format!("books/{book}"),
        format!("books/{book}/detail"),
        "me/stats".to_owned(),
    ];
    for path in &paths {
        let told = shelf.by_key(&kept_out, "GET", path).await;
        assert_eq!(told.status, 200, "{path}: {}", told.body);
        let told = told.body.to_string();
        for private in [recording, "\"recording\":{", "N. Reader"] {
            assert!(!told.contains(private), "{path}: {told}");
        }
    }
    for key in [&inside, &everything] {
        let listed = shelf.by_key(key, "GET", "books").await.body;
        assert_eq!(listed["books"][0]["recording"]["id"], recording, "{listed}");
    }
    let listening = shelf.by_key(&kept_out, "GET", "books?status=listening").await.body;
    assert_eq!(listening["books"], json!([]));
}

impl Shelf {
    async fn has_begun_nothing(&self, key: &str) {
        for path in ["books?status=reading", "books?status=finished", "books?sort=opened"] {
            let told = self.by_key(key, "GET", path).await;
            assert_eq!(told.status, 200, "{path}: {}", told.body);
            let begun = told.body["books"].as_array().unwrap();
            assert!(
                begun
                    .iter()
                    .all(|book| book["status"] == "unread" && path.contains("sort")),
                "{path}: {}",
                told.body
            );
        }
        let listed = self.by_key(key, "GET", "books").await.body;
        let book = &listed["books"][0];
        assert_eq!((&book["status"], &book["startedIn"]), (&json!("unread"), &json!(null)));
        assert!(book["progressPercent"] == 0, "{book}");
        let id = book["id"].as_str().unwrap();
        for path in [
            format!("books/{id}"),
            format!("books/{id}/detail"),
            "home".to_owned(),
            "search?query=writer".to_owned(),
            "authors".to_owned(),
        ] {
            let told = self.by_key(key, "GET", &path).await.body.to_string();
            for begun in [
                "\"status\":\"reading\"",
                "\"status\":\"finished\"",
                "\"startedIn\":\"",
                "\"progressPercent\":5",
                "\"progressPercent\":7",
                "The attic",
                "\"reading\":1",
            ] {
                assert!(!told.contains(begun), "{path} {begun}: {told}");
            }
        }
    }
}

#[tokio::test]
async fn a_place_in_a_recording_outside_a_keys_libraries_stays_out_of_the_books_status() {
    let (shelf, open) = Shelf::heard_beside_an_open_library().await;
    assert_eq!(shelf.only().await["status"], "reading");
    shelf.has_begun_nothing(&shelf.key(Some(&[&open])).await).await;
    for key in [shelf.key(Some(&[&shelf.library])).await, shelf.key(None).await] {
        let listed = shelf.by_key(&key, "GET", "books").await.body;
        assert_eq!(listed["books"][0]["status"], "reading", "{listed}");
    }
}

const ATTIC: &str = "
INSERT INTO library_connection(id,base_url) VALUES('member-attic','https://attic.invalid');
INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
    VALUES('member-attic','attic','The attic','kavita',9,x'01',0);
INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
    VALUES('attic-copy',?BOOK?,'member-attic','2','22','origin',0);
INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
    VALUES('member-attic','2','1','Orchard','orchard','2026-01-01','2026-01-01',1,1);
INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,sort_title,pages,added_at)
    VALUES('member-attic','2','22','attic-copy',?BOOK?,0,'Orchard','orchard',100,'2026-01-01');
INSERT INTO catalog_progress(principal_id,connection_id,upstream_series,upstream_chapter,pages_read,last_read_at)
    SELECT id,'member-attic','2','22',50,'2026-12-20T10:00:00' FROM library_reader WHERE name='ann';
INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
    VALUES('orchard-edition',?BOOK?,'sha','wp-epub-text-1');
WITH RECURSIVE part(at) AS (SELECT 0 UNION ALL SELECT at+1 FROM part WHERE at<99)
INSERT INTO reading_resource SELECT 'orchard-edition','c'||at,'The lamp is lit.','sha' FROM part;
";

#[tokio::test]
async fn a_page_place_in_another_library_stays_away_from_a_limited_key() {
    let shelf = Shelf::new(None).await;
    let book = shelf.only().await["id"].as_str().unwrap().to_owned();
    let seeded = ATTIC.replace("?BOOK?", &format!("'{book}'"));
    shelf.house.db.execute_batch(&seeded).unwrap();
    let place = "editions/orchard-edition/progress";
    let everything = shelf.key(None).await;
    let listed = shelf.by_key(&everything, "GET", "books").await.body;
    assert_eq!(listed["books"][0]["startedIn"], "The attic", "{listed}");
    let told = shelf.by_key(&everything, "GET", place).await;
    assert_eq!(
        (told.status, &told.body["estimate"]),
        (200, &json!(true)),
        "{}",
        told.body
    );
    let limited = shelf.key(Some(&[&shelf.library])).await;
    shelf.has_begun_nothing(&limited).await;
    let told = shelf.by_key(&limited, "GET", place).await;
    assert_eq!(told.status, 204, "{}", told.body);
}

#[tokio::test]
async fn a_key_reaches_no_recording_music_export_or_question() {
    let (shelf, open) = Shelf::heard_beside_an_open_library().await;
    let both = shelf.only().await;
    let book = both["id"].as_str().unwrap();
    let recording = both["recording"]["id"].as_str().unwrap();
    for key in [shelf.key(None).await, shelf.key(Some(&[&open])).await] {
        for (method, path) in [
            ("GET", "me/audiobooks".to_owned()),
            ("GET", format!("me/audiobooks/{recording}")),
            ("GET", format!("me/audiobooks/{recording}/cover")),
            ("GET", format!("me/audiobooks/{recording}/parts/0")),
            ("GET", format!("me/audiobooks/{recording}/place")),
            ("PUT", format!("me/audiobooks/{recording}/place")),
            ("GET", format!("me/books/{recording}/music")),
            ("PUT", format!("me/books/{recording}/music")),
            ("GET", format!("me/books/{book}/music")),
            ("POST", format!("me/books/{book}/music/chapter")),
            ("GET", "me/export".to_owned()),
            ("POST", "me/export-link".to_owned()),
            ("GET", format!("books/{book}/question")),
            ("POST", format!("books/{book}/question/first")),
            ("GET", format!("books/{book}/catch-up")),
            ("GET", format!("books/{book}/recap-scopes")),
            ("GET", format!("books/{book}/test-me")),
        ] {
            let told = shelf.by_key(&key, method, &path).await;
            assert_eq!(
                (told.status, &told.body["code"]),
                (403, &json!("api_key_scope")),
                "{method} {path}: {}",
                told.body
            );
        }
    }
}

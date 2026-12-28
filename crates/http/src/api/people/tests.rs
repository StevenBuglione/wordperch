use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, header};
use serde_json::{Value, json};
use wordperch_content::helper::{Helper, Limits};
use wordperch_testkit::library::data::AUTHORS;

use crate::api::browse::tests::linked::Linked;
use crate::api::catalog_sync;

mod agreed;
mod outside;

const DRAWS: &str = r#"#!/bin/sh
read -r asked
small=${asked##*\"small\":\"}; small=${small%%\"*}
large=${asked##*\"large\":\"}; large=${large%%\"*}
printf 'a small picture' > "$small"
printf 'a large picture' > "$large"
printf '{"status":"done","result":{"kind":"portrait","width":640,"height":800}}'
"#;

struct Shelf {
    ada: Linked,
    _helper: tempfile::TempDir,
}

struct Sent {
    status: u16,
    headers: HeaderMap,
    bytes: Vec<u8>,
}

impl Shelf {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("draws");
        std::fs::write(&program, DRAWS).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut ada = Linked::new().await;
        let server = Arc::get_mut(&mut ada.house.server).unwrap();
        server.prepare.helper = Some(Helper::new(program, Limits::default()));
        server.config.plugins.folder = folder.path().join("plugins");
        let shelf = Self { ada, _helper: folder };
        shelf.sync().await;
        shelf
    }

    async fn sync(&self) {
        self.ask("books").await;
        let house = &self.ada.house;
        catalog_sync::round(&house.server, &Arc::default()).await.unwrap();
        for _ in 0..200 {
            if house.count("SELECT count(*) FROM person_detail WHERE field='portrait' AND origin='library'") > 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the library's writers were not kept after a sync");
    }

    async fn sync_again(&self) {
        let house = &self.ada.house;
        house.server.people.asked.lock().unwrap().clear();
        for old in [
            "UPDATE catalog_sync SET started_at=0, finished_at=0",
            "DELETE FROM person_detail WHERE origin='library'",
        ] {
            house.db.execute(old, []).unwrap();
        }
        self.sync().await;
    }

    async fn ask(&self, path: &str) -> Value {
        let reply = self.ada.house.call("GET", path, &self.ada.cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    async fn author(&self, name: &str) -> Value {
        let list = self.ask("authors").await;
        let found = list["authors"].as_array().unwrap().iter().find(|a| a["name"] == name);
        found.unwrap().clone()
    }

    async fn id_of(&self, name: &str) -> String {
        self.author(name).await["id"].as_str().unwrap().replace('/', "%2F")
    }

    async fn admin(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let house = &self.ada.house;
        let reply = house.call(method, path, &house.owner, body).await;
        (reply.status, reply.body)
    }

    async fn upload(&self, path: &str, bytes: &'static [u8]) -> u16 {
        let sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, "https://reader.example.test")
            .header(header::COOKIE, &self.ada.house.owner)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(Body::from(bytes))
            .unwrap();
        self.ada.house.send(sent).await.status
    }

    async fn picture(&self, path: &str) -> Sent {
        let asked = Request::builder()
            .uri(format!("/api/v2/{path}"))
            .header(header::COOKIE, &self.ada.cookie)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.ada.house.server.serve(asked)).await.unwrap();
        let (parts, body) = reply.into_parts();
        Sent {
            status: parts.status.as_u16(),
            headers: parts.headers,
            bytes: to_bytes(body, 65_536).await.unwrap().to_vec(),
        }
    }
}

#[tokio::test]
async fn a_sync_brings_what_the_library_knows_about_its_writers() {
    let shelf = Shelf::new().await;
    let [mara, jory] = AUTHORS;
    let row = shelf.author(mara.name).await;
    let version = row["portrait"].as_str().unwrap();
    let id = shelf.id_of(mara.name).await;
    let detail = shelf.ask(&format!("authors/{id}")).await;
    let library = json!({ "kind": "library", "name": "North" });
    assert_eq!(
        detail["biography"],
        json!({ "text": mara.biography.unwrap(), "source": library })
    );
    assert_eq!(
        detail["portrait"],
        json!({ "version": version, "width": 640, "height": 800, "source": library })
    );
    assert_eq!(detail.get("years"), None);

    let row = shelf.author(jory.name).await;
    assert_eq!(row.get("portrait"), None);
    let detail = shelf.ask(&format!("authors/{}", shelf.id_of(jory.name).await)).await;
    assert_eq!((detail.get("biography"), detail.get("portrait")), (None, None));
}

#[tokio::test]
async fn a_portrait_is_sent_in_both_sizes_and_kept_by_the_device_only_under_its_version() {
    let shelf = Shelf::new().await;
    let row = shelf.author(AUTHORS[0].name).await;
    let (id, version) = (shelf.id_of(AUTHORS[0].name).await, row["portrait"].as_str().unwrap());
    let small = shelf
        .picture(&format!("authors/{id}/portrait?size=small&v={version}"))
        .await;
    assert_eq!(
        (small.status, small.bytes.as_slice()),
        (200, b"a small picture".as_slice())
    );
    assert_eq!(small.headers[header::CONTENT_TYPE], "image/jpeg");
    assert_eq!(
        small.headers[header::CACHE_CONTROL],
        "private, max-age=31536000, immutable"
    );
    for path in ["portrait", "portrait?v=older"] {
        let large = shelf.picture(&format!("authors/{id}/{path}")).await;
        assert_eq!(
            (large.status, large.bytes.as_slice()),
            (200, b"a large picture".as_slice())
        );
        assert!(
            !large.headers[header::CACHE_CONTROL]
                .to_str()
                .unwrap()
                .contains("immutable")
        );
    }
}

#[tokio::test]
async fn a_writer_whose_books_the_reader_may_not_see_shows_nothing() {
    let shelf = Shelf::new().await;
    let id = shelf.id_of(AUTHORS[0].name).await;
    shelf.ada.allow_only("@north/99");
    let hidden = shelf.picture(&format!("authors/{id}/portrait")).await;
    assert_eq!(hidden.status, 404);
}

#[tokio::test]
async fn what_an_admin_writes_or_removes_outlives_the_next_sync() {
    let shelf = Shelf::new().await;
    let id = shelf.id_of(AUTHORS[0].name).await;
    let admin = format!("admin/authors/{id}");
    let (status, before) = shelf.admin("GET", &admin, Value::Null).await;
    assert_eq!(status, 200, "{before}");
    assert_eq!(before["choices"], json!({ "biography": "found", "portrait": "found" }));
    let found = json!({ "biography": before["biography"]["source"], "portrait": before["portrait"]["source"] });
    assert_eq!(
        (&before["found"], &found["biography"]["kind"]),
        (&found, &json!("library"))
    );

    let words = json!({ "text": "<b>Our</b> own words.", "language": "en" });
    let (status, own) = shelf.admin("PUT", &format!("{admin}/biography"), words).await;
    assert_eq!(status, 200, "{own}");
    assert_eq!(own["choices"]["biography"], "own");
    let (_, gone) = shelf.admin("DELETE", &format!("{admin}/portrait"), Value::Null).await;
    assert_eq!(
        (gone["choices"]["portrait"].as_str(), gone.get("portrait")),
        (Some("nothing"), None)
    );
    assert_eq!(gone["found"], found, "what was found is still told");

    shelf.sync_again().await;
    let shown = shelf.ask(&format!("authors/{id}")).await;
    let source = json!({ "kind": "admin", "name": "" });
    assert_eq!(
        shown["biography"],
        json!({ "text": "Our own words.", "language": "en", "source": source })
    );
    assert_eq!(shown.get("portrait"), None);
    assert_eq!(shelf.picture(&format!("authors/{id}/portrait")).await.status, 404);

    for field in ["biography", "portrait"] {
        let (status, _) = shelf
            .admin("POST", &format!("{admin}/{field}/found"), Value::Null)
            .await;
        assert_eq!(status, 200, "{field}");
    }
    assert_eq!(shelf.admin("GET", &admin, Value::Null).await.1, before);
}

#[tokio::test]
async fn an_admins_own_portrait_is_shown_from_the_database() {
    let shelf = Shelf::new().await;
    let id = shelf.id_of(AUTHORS[1].name).await;
    assert_eq!(
        shelf.upload(&format!("admin/authors/{id}/portrait"), b"a photo").await,
        200
    );
    let version = shelf.author(AUTHORS[1].name).await["portrait"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(shelf.ada.house.count("SELECT count(*) FROM person_portrait"), 1);
    let sent = shelf.picture(&format!("authors/{id}/portrait?v={version}")).await;
    assert_eq!(
        (sent.status, sent.bytes.as_slice()),
        (200, b"a large picture".as_slice())
    );
}

#[tokio::test]
async fn only_an_admin_changes_an_author_and_only_one_who_wrote_something() {
    let shelf = Shelf::new().await;
    let id = shelf.id_of(AUTHORS[0].name).await;
    let path = format!("admin/authors/{id}/biography");
    let words = json!({ "text": "Mine." });
    let reader = shelf
        .ada
        .house
        .call("PUT", &path, &shelf.ada.cookie, words.clone())
        .await;
    assert!(matches!(reader.status, 401 | 403), "{}", reader.status);
    for missing in ["7", "@north%2F999", "@nowhere%2F7", "@"] {
        let path = format!("admin/authors/{missing}/biography");
        assert_eq!(shelf.admin("PUT", &path, words.clone()).await.0, 404, "{missing}");
    }
    for wrong in [
        json!({ "text": "" }),
        json!({ "text": "<p></p>" }),
        json!({ "text": "a".repeat(4001) }),
        json!({ "text": "Mine.", "language": "not a language" }),
    ] {
        assert_eq!(shelf.admin("PUT", &path, wrong.clone()).await.0, 422, "{wrong}");
    }
    let sent = shelf.admin("PUT", &format!("admin/authors/{id}/portrait"), words).await;
    assert_eq!(sent.0, 415);
}

#[tokio::test]
async fn what_an_admin_changes_about_an_author_is_told_to_readers() {
    let shelf = Shelf::new().await;
    let path = format!("admin/authors/{}", shelf.id_of(AUTHORS[0].name).await);
    let mark = async || shelf.ask("devices/now").await["changed"].clone();
    let before = mark().await;
    assert_eq!(shelf.admin("GET", &path, Value::Null).await.0, 200);
    assert_eq!(mark().await, before, "looking changes nothing");
    let words = json!({ "text": "Our own words." });
    let written = shelf.admin("PUT", &format!("{path}/biography"), words).await;
    assert_eq!(written.0, 200, "{}", written.1);
    assert_ne!(mark().await, before);
}

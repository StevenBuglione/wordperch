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
        Arc::get_mut(&mut ada.house.server).unwrap().prepare.helper = Some(Helper::new(program, Limits::default()));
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

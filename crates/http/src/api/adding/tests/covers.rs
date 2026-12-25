use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use axum::body::to_bytes;
use wordperch_content::helper::{Helper, Limits};
use wordperch_content::picture::LARGEST_FILE;
use wordperch_testkit::library::data::READER;

use super::*;
use crate::api::browse::tests::linked;

const DRAWS: &str = r#"#!/bin/sh
read -r asked
case $asked in *\"portrait\"*) ;; *) exit 1 ;; esac
from=${asked##*\"from\":\"}; from=${from%%\"*}
small=${asked##*\"small\":\"}; small=${small%%\"*}
large=${asked##*\"large\":\"}; large=${large%%\"*}
IFS= read -r picture < "$from" || test -n "$picture" || exit 1
case $picture in
  *broken*) printf '{"status":"failed","code":"unreadable"}'; exit ;;
esac
printf 'small' > "$small"
printf 'drawn from %s' "$picture" > "$large"
printf '{"status":"done","result":{"kind":"portrait","width":640,"height":960}}'
"#;

pub(super) struct Drawing {
    pub(super) home: Home,
    pub(super) _folder: tempfile::TempDir,
}

pub(super) fn draws(mut home: Home) -> Drawing {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("draws");
    std::fs::write(&program, DRAWS).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let server = Arc::get_mut(&mut home.house.server).unwrap();
    server.prepare.helper = Some(Helper::new(program, Limits::default()));
    Drawing { home, _folder: folder }
}

pub(super) fn illustrated() -> Vec<u8> {
    book::illustrated("<dc:title>The Lantern Road</dc:title>", "The lamp is lit at dusk.")
}

impl Home {
    async fn choose(&self, who: &str, book: &str, kind: &str, picture: &[u8]) -> Reply {
        let sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/books/{}/own-cover", book.replace('/', "%2F")))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, kind)
            .header(header::COOKIE, who)
            .body(Body::from(picture.to_vec()))
            .unwrap();
        self.house.send(sent).await
    }

    pub(super) async fn chooses(&self, who: &str, book: &str, picture: &str) -> Value {
        let reply = self
            .choose(who, book, "application/octet-stream", picture.as_bytes())
            .await;
        assert_eq!(reply.status, 200, "{picture}: {}", reply.body);
        reply.body
    }

    pub(super) async fn takes_back(&self, who: &str, book: &str) -> Reply {
        let path = format!("books/{}/own-cover", book.replace('/', "%2F"));
        self.ask(who, "DELETE", &path, Value::Null).await
    }

    pub(super) async fn cover(&self, who: &str, book: &str) -> (u16, String) {
        self.picture(who, &format!("books/{}/cover", book.replace('/', "%2F")))
            .await
    }

    async fn picture(&self, who: &str, path: &str) -> (u16, String) {
        let asked = Request::get(format!("/api/v2/{path}"))
            .header(header::COOKIE, who)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.house.server.serve(asked)).await.unwrap();
        let status = reply.status().as_u16();
        let bytes = to_bytes(reply.into_body(), LARGEST_FILE).await.unwrap();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    pub(super) async fn cover_found(&self, who: &str, book: &str) -> (u16, String) {
        self.picture(who, &format!("books/{}/cover?of=found", book.replace('/', "%2F")))
            .await
    }

    pub(super) async fn own_cover(&self, who: &str, book: &str) -> Value {
        let path = format!("books/{}/detail", book.replace('/', "%2F"));
        self.get(who, &path).await["ownCover"].take()
    }

    fn pictures(&self) -> i64 {
        self.house.count("SELECT count(*) FROM own_cover")
    }
}

pub(super) fn drawn(picture: &str) -> (u16, String) {
    (200, format!("drawn from {picture}"))
}

#[tokio::test]
async fn a_private_books_cover_is_its_owners_and_can_be_taken_back() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let shared = home.add(&home.bea, "gate.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    let before = home.cover(&home.bea, book).await;
    let none = json!({ "editable": true, "found": { "kind": "file" } });
    assert_eq!(home.own_cover(&home.bea, book).await, none);
    let first = home.chooses(&home.bea, book, "a red lamp").await;
    assert_eq!(home.cover(&home.bea, book).await, drawn("a red lamp"));
    assert_eq!(home.own_cover(&home.bea, book).await, first);
    assert_eq!(first["you"], json!(true));
    assert_eq!(home.cover_found(&home.bea, book).await, before);
    let second = home.chooses(&home.bea, book, "a blue lamp").await;
    assert_ne!(first["version"], second["version"]);
    assert_eq!(home.pictures(), 1);
    for who in [&home.ada, &home.carl] {
        assert_eq!(home.cover(who, book).await.0, 404);
        assert_eq!(
            home.choose(who, book, "application/octet-stream", b"mine").await.status,
            404
        );
        assert_eq!(home.takes_back(who, book).await.status, 404);
    }
    assert_eq!(home.cover(&home.bea, book).await, drawn("a blue lamp"));
    let back = home.takes_back(&home.bea, book).await;
    assert_eq!((back.status, back.body), (200, none));
    assert_eq!(home.cover(&home.bea, book).await, before);
}

#[tokio::test]
async fn what_is_not_a_picture_is_refused_and_changes_nothing() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    home.chooses(&home.bea, book, "a red lamp").await;
    let large = vec![b'a'; LARGEST_FILE + 1];
    let cases: [(&str, &[u8], u16, &str); 4] = [
        ("image/jpeg", b"a lamp", 415, "expected_binary"),
        ("application/octet-stream", &large, 413, "request_too_large"),
        ("application/octet-stream", b"broken", 422, "invalid_cover"),
        ("application/octet-stream", b"", 422, "invalid_cover"),
    ];
    for (kind, picture, status, code) in cases {
        let reply = home.choose(&home.bea, book, kind, picture).await;
        assert_eq!((reply.status, &reply.body["code"]), (status, &json!(code)));
    }
    assert_eq!(home.cover(&home.bea, book).await, drawn("a red lamp"));
}

#[tokio::test]
async fn a_shared_books_cover_is_everyones_and_needs_the_right_to_edit() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    home.show(&home.bea, &item, "everyone").await;
    home.chooses(&home.bea, book, "a red lamp").await;
    home.permit("carl", true, false, None);
    for who in [&home.ada, &home.bea, &home.carl] {
        assert_eq!(home.cover(who, book).await, drawn("a red lamp"));
    }
    assert_eq!(home.own_cover(&home.carl, book).await["editable"], json!(false));
    let refused = home.choose(&home.carl, book, "application/octet-stream", b"mine").await;
    assert_eq!(
        (refused.status, &refused.body["code"]),
        (403, &json!("permission_denied"))
    );
    assert_eq!(home.takes_back(&home.carl, book).await.status, 403);
    home.chooses(&home.ada, book, "a green lamp").await;
    assert_eq!(home.cover(&home.bea, book).await, drawn("a green lamp"));
}

#[tokio::test]
async fn a_library_books_cover_is_changed_here_for_everyone_by_those_who_may() {
    let (home, _kavita) = Home::connected().await;
    let Drawing { home, _folder } = draws(home);
    linked::bind(&home.house, &home.id("bea"), &READER);
    linked::sync(&home.house, &[&home.ada, &home.bea]).await;
    let books = home.get(&home.bea, "books?series=%40north%2F10&sort=title").await;
    let book = text(&books["books"][0], "id").to_owned();
    home.permit("bea", true, false, None);
    let before = home.cover(&home.bea, &book).await;
    let theirs = json!({ "editable": false, "found": { "kind": "library", "name": "North" } });
    assert_eq!(home.own_cover(&home.bea, &book).await, theirs);
    assert_eq!(
        home.choose(&home.bea, &book, "application/octet-stream", b"mine")
            .await
            .status,
        403
    );
    home.chooses(&home.ada, &book, "a red lamp").await;
    assert_eq!(home.cover(&home.bea, &book).await, drawn("a red lamp"));
    assert_eq!(home.cover_found(&home.bea, &book).await, before);
    assert_eq!(home.own_cover(&home.bea, &book).await.get("you"), None);
    assert_eq!(home.takes_back(&home.ada, &book).await.status, 200);
    assert_eq!(home.cover(&home.bea, &book).await, before);
}

#[tokio::test]
async fn a_picture_goes_with_its_book_and_with_its_person() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    let before = home.cover(&home.bea, book).await;
    home.chooses(&home.bea, book, "a red lamp").await;
    home.remove(&home.bea, &item).await;
    assert_eq!(home.pictures(), 0);
    let again = home.add(&home.bea, "road.epub", &illustrated()).await;
    assert_eq!(again["book"]["id"], item["book"]["id"]);
    assert_eq!(home.cover(&home.bea, book).await, before);
    home.chooses(&home.bea, book, "a blue lamp").await;
    let shared = home.add(&home.bea, "gate.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    home.chooses(&home.bea, text(&shared["book"], "id"), "a gate").await;
    let gone = home.ask(&home.bea, "DELETE", "me", json!({})).await;
    assert!(matches!(gone.status, 200 | 204), "{} {}", gone.status, gone.body);
    assert_eq!(home.pictures(), 1);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM own_cover WHERE chosen_by IS NOT NULL"),
        0
    );
    assert_eq!(
        home.cover(&home.carl, text(&shared["book"], "id")).await,
        drawn("a gate")
    );
}

#[tokio::test]
async fn a_private_picture_never_gets_onto_the_sign_in_page() {
    let Drawing { home, _folder } = draws(Home::new().await);
    home.house
        .db
        .execute(
            "INSERT OR REPLACE INTO server_setting(name,value) VALUES('sign_in_covers','true')",
            [],
        )
        .unwrap();
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    home.chooses(&home.bea, book, "a red lamp").await;
    home.cover(&home.bea, book).await;
    assert_eq!(home.wall(), 0);
    home.show(&home.bea, &item, "everyone").await;
    home.cover(&home.carl, book).await;
    assert_eq!(home.wall(), 1);
    home.takes_back(&home.bea, book).await;
    assert_eq!(home.wall(), 0);
}

#[tokio::test]
async fn ones_own_file_of_a_library_book_can_have_another_cover_than_the_library() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let shared = home.add(&home.bea, "gate.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    home.permit("carl", true, false, None);
    let annotated = volume(
        "The Lantern Road",
        "Mara Ellison",
        Some(("The River Gate", "3")),
        "<dc:subject>Mine</dc:subject>",
    );
    let own = home.add(&home.carl, "mine.epub", &annotated).await;
    let book = text(&shared["book"], "id");
    assert_eq!(own["book"]["id"], shared["book"]["id"], "{own}");
    home.chooses(&home.ada, book, "for everyone").await;
    assert_eq!(home.cover(&home.carl, book).await, drawn("for everyone"));
    home.house
        .db
        .execute(
            "INSERT OR REPLACE INTO server_setting(name,value) VALUES('sign_in_covers','true')",
            [],
        )
        .unwrap();
    home.chooses(&home.carl, book, "for carl").await;
    assert_eq!(home.cover(&home.carl, book).await, drawn("for carl"));
    assert_eq!(home.wall(), 0);
    for who in [&home.ada, &home.bea] {
        assert_eq!(home.cover(who, book).await, drawn("for everyone"));
        assert_eq!(home.own_cover(who, book).await["editable"], json!(true));
    }
    assert_eq!(home.takes_back(&home.carl, book).await.status, 200);
    assert_eq!(home.cover(&home.carl, book).await, drawn("for everyone"));
    assert_eq!(home.cover(&home.ada, book).await, drawn("for everyone"));
}

#[tokio::test]
async fn a_book_without_a_cover_says_so_until_one_is_chosen() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let item = home.add(&home.bea, "gate.epub", &lantern()).await;
    let book = text(&item["book"], "id");
    let path = format!("{PATH}/{}", text(&item, "id"));
    assert_eq!(item["book"]["cover"], json!(false));
    assert_eq!(home.cover_found(&home.bea, book).await.0, 404);
    let chosen = home.chooses(&home.bea, book, "a gate").await;
    assert_eq!(chosen["found"], json!({ "kind": "none" }));
    assert_eq!(home.get(&home.bea, &path).await["book"]["cover"], json!(true));
    assert_eq!(home.cover_found(&home.bea, book).await.0, 404);
    assert_eq!(home.cover(&home.bea, book).await, drawn("a gate"));
}

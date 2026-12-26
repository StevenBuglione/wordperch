use std::fs;
use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use serde_json::{Value, json};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{Account, OWNER, READER, RESTRICTED};

use super::wall::NONE;
use crate::api::browse::tests::linked::{bind, connect, sync};
use crate::api::catalog::tests::Shelves;
use crate::{Services, Tested};

const FOR_ALL: [&str; 2] = ["Riverside Tales", "The Lantern"];

struct Home {
    shelves: Shelves,
    main: FakeKavita,
    _north: FakeKavita,
}

impl Home {
    fn new() -> Self {
        let (shelves, north) = Shelves::reaching(connect);
        shelves.turns_the_wall(true);
        Self {
            shelves,
            main: FakeKavita::start().unwrap(),
            _north: north,
        }
    }

    async fn reader(&self, name: &str, theirs: &Account) -> String {
        let cookie = self.shelves.enroll(name).await;
        self.shelves.main_library(name, &self.main, theirs);
        cookie
    }

    async fn opened_by(&self, cookies: &[&str]) {
        sync(&self.shelves.house, cookies).await;
        for cookie in cookies {
            self.shelves.looks_at_every_cover(cookie).await;
        }
    }

    async fn on_the_wall(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for path in self.shelves.stranger_sees().await {
            assert_eq!(self.shelves.stranger_gets(&path).await.0, 200, "{path}");
            found.push(self.title_in(path.trim_start_matches("showcase/")));
        }
        found.sort();
        found.dedup();
        found
    }

    fn title_in(&self, slot: &str) -> String {
        let mut walls = fs::read_dir(self.shelves.house.server.config.assets.join("showcase")).unwrap();
        let book = walls
            .find_map(|wall| fs::read_to_string(wall.unwrap().path().join(format!("{slot}.book"))).ok())
            .unwrap();
        self.shelves
            .house
            .db
            .query_row(
                "SELECT s.name FROM catalog_book b
                 JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
                 WHERE b.book_id=?",
                [book],
                |row| row.get(0),
            )
            .unwrap()
    }
}

#[tokio::test]
async fn beside_a_kavita_only_libraries_every_reader_has_are_on_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let bea = home.reader("bea", &READER).await;
    home.opened_by(&[&ada, &bea]).await;
    assert_eq!(home.on_the_wall().await, FOR_ALL, "bea has no account in the archive");
}

#[tokio::test]
async fn a_picture_on_the_sign_in_page_is_the_cover_itself_and_may_be_kept_for_an_hour() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    home.opened_by(&[&ada]).await;
    let covers = home.shelves.stranger_sees().await;
    assert_eq!(covers.len(), 4);
    for path in covers {
        let sent = Request::get(format!("/api/v2/{path}")).body(Body::empty()).unwrap();
        let reply = Box::pin(home.shelves.house.server.serve(sent)).await.unwrap();
        let told = |name: &str| reply.headers()[name].to_str().unwrap().to_owned();
        assert_eq!(told("content-type"), "image/png");
        assert_eq!(told("cache-control"), "public, max-age=3600");
        assert_eq!(told("x-content-type-options"), "nosniff");
    }
}

#[tokio::test]
async fn a_library_only_some_readers_are_allowed_is_not_on_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let kit = home.reader("kit", &RESTRICTED).await;
    home.shelves.only_sees("kit", &["2"]);
    home.opened_by(&[&ada, &kit]).await;
    assert_eq!(home.on_the_wall().await, ["Old Ledger"]);
}

#[tokio::test]
async fn books_above_a_readers_age_limit_are_not_on_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let kit = home.reader("kit", &RESTRICTED).await;
    home.opened_by(&[&ada, &kit]).await;
    assert_eq!(home.on_the_wall().await, ["Old Ledger", "The Lantern"]);
}

#[tokio::test]
async fn nothing_is_on_the_sign_in_page_until_every_readers_libraries_are_known() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    home.opened_by(&[&ada]).await;
    let bea = home.reader("bea", &READER).await;
    home.shelves.looks_at_every_cover(&ada).await;
    assert_eq!(home.on_the_wall().await, NONE, "nobody knows yet what bea may open");
    home.opened_by(&[&ada, &bea]).await;
    assert_eq!(home.on_the_wall().await, FOR_ALL);
    home.shelves.change("UPDATE catalog_sync SET libraries=NULL", []);
    assert_eq!(home.on_the_wall().await, NONE, "an older version kept no libraries");
}

#[tokio::test]
async fn a_reader_the_kavita_no_longer_knows_keeps_its_books_off_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let bea = home.reader("bea", &READER).await;
    home.opened_by(&[&ada, &bea]).await;
    assert_eq!(home.on_the_wall().await, FOR_ALL);
    let theirs = home.shelves.id("bea");
    home.shelves.change(
        "UPDATE catalog_sync SET failure='upstream_denied' WHERE principal_id=?",
        [&theirs],
    );
    assert_eq!(home.on_the_wall().await, NONE);
}

#[tokio::test]
async fn a_reader_without_a_kavita_account_keeps_its_books_off_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    home.shelves.enroll("dov").await;
    home.opened_by(&[&ada]).await;
    assert_eq!(home.on_the_wall().await, NONE);
    home.shelves.turn_off("dov");
    home.shelves.looks_at_every_cover(&ada).await;
    assert_eq!(home.on_the_wall().await.len(), 3, "everyone left may open them all");
    home.shelves.turn_off("ada");
    assert_eq!(home.on_the_wall().await, NONE, "there is nobody left");
}

#[tokio::test]
async fn a_readers_own_server_and_added_books_stay_off_the_sign_in_page_beside_a_kavita() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let bea = home.reader("bea", &READER).await;
    let id = home.shelves.id("bea");
    bind(&home.shelves.house, &id, &OWNER);
    let mine = home.shelves.pictured("Mine", "The Paper Boat", Some(&id));
    home.shelves.keeps_the_file_of("Mine", &mine);
    let ours = home
        .shelves
        .pictured("Ours", "The Tin Whistle", Some(&home.shelves.id("ada")));
    home.shelves.keeps_the_file_of("Ours", &ours);
    home.shelves.change(
        "UPDATE added_library SET shared=1,owner_id=NULL WHERE connection_id=?",
        [&ours],
    );
    home.opened_by(&[&bea]).await;
    assert_eq!(home.on_the_wall().await, NONE, "ada's libraries aren't known yet");
    home.opened_by(&[&ada, &bea]).await;
    assert_eq!(home.on_the_wall().await, FOR_ALL);
    assert_eq!(home.shelves.stranger_sees().await.len(), 3);
}

#[tokio::test]
async fn a_lent_book_is_not_on_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let bea = home.reader("bea", &READER).await;
    home.opened_by(&[&ada, &bea]).await;
    let books = home.shelves.books(&ada).await;
    let (_, ledger) = books.iter().find(|(title, _)| title == "Old Ledger").unwrap();
    let to = json!({ "borrower": home.shelves.id("bea") });
    let house = &home.shelves.house;
    let lent = house.call("POST", &format!("books/{ledger}/loans"), &ada, to).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    let cover = house
        .call("GET", &format!("books/{ledger}/cover"), &bea, Value::Null)
        .await;
    assert_eq!(cover.status, 200);
    assert_eq!(home.on_the_wall().await, FOR_ALL);
}

#[tokio::test]
async fn covers_leave_the_sign_in_page_when_a_reader_may_no_longer_open_them() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    let kit = home.reader("kit", &RESTRICTED).await;
    home.opened_by(&[&ada, &kit]).await;
    assert_eq!(home.on_the_wall().await, ["Old Ledger", "The Lantern"]);
    home.shelves.only_sees("kit", &["1"]);
    assert_eq!(home.on_the_wall().await, ["The Lantern"]);
    home.shelves
        .change("UPDATE catalog_book SET age_rating=18 WHERE upstream_series='10'", []);
    assert_eq!(home.on_the_wall().await, NONE);
}

#[tokio::test]
async fn pictures_an_earlier_version_kept_are_not_on_the_sign_in_page() {
    let home = Home::new();
    let ada = home.reader("ada", &OWNER).await;
    sync(&home.shelves.house, &[&ada]).await;
    let assets = Arc::clone(&home.shelves.house.server).config.assets.clone();
    let wall = <Tested as Services>::LibraryShowcase::new(&assets, "c1");
    for (_, book) in home.shelves.books(&ada).await {
        wall.remember(&book, "image/png", b"kept").unwrap();
    }
    assert_eq!(home.shelves.stranger_sees().await, NONE);
    assert_eq!(home.shelves.stranger_gets("showcase/0").await.0, 404);
}

#[tokio::test]
async fn without_a_kavita_a_folder_only_some_readers_are_allowed_is_not_on_the_sign_in_page() {
    let shelves = Shelves::new();
    let attic = shelves.pictured("Attic", "The Lantern Road", None);
    let cellar = shelves.pictured("Cellar", "The Paper Boat", None);
    let ada = shelves.enroll("ada").await;
    shelves.enroll("bea").await;
    shelves.turns_the_wall(true);
    shelves.only_sees("bea", &[&attic]);
    shelves.looks_at_every_cover(&ada).await;
    assert_eq!(shelves.stranger_sees().await.len(), 1, "only the attic is everyone's");
    shelves.only_sees("bea", &[&cellar]);
    assert_eq!(shelves.stranger_sees().await, NONE);
    assert_eq!(shelves.stranger_gets("showcase/0").await.0, 404);
}

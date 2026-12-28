use serde_json::{Value, json};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::OWNER;

use super::Shelves;
use crate::api::home;
use crate::api::prepare::evict;

impl Shelves {
    async fn owner_asks(&self, method: &str, path: &str, body: Value) -> Value {
        let reply = self.house.call(method, path, &self.house.owner, body).await;
        assert_eq!(reply.status, 200, "{method} {path}: {}", reply.body);
        reply.body
    }

    pub(super) async fn starts(&self, name: &str, cookie: &str, title: &str) -> String {
        let books = self.books(cookie).await;
        let book = books.into_iter().find(|(known, _)| known == title).unwrap().1;
        let opened = self.prepares(cookie, &book).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        let edition = opened.body["editionId"].as_str().unwrap().to_owned();
        self.change(
            "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision)
             VALUES(?,?,'one.xhtml',40,3)",
            [&self.id(name), &edition],
        );
        self.change(
            "INSERT OR REPLACE INTO offline_original(sha256,bytes,last_read_at,evicted_at)
             SELECT source_sha256,9000000000000,0,NULL FROM reading_edition WHERE id=?",
            [&edition],
        );
        book
    }

    pub(super) fn let_go(&self) -> i64 {
        self.house
            .count("SELECT count(*) FROM offline_original WHERE evicted_at IS NOT NULL")
    }

    async fn shelf(&self, cookie: &str, name: &str, shared: bool) -> String {
        let asked = json!({ "name": name, "kind": "collection", "shared": shared });
        let made = self.house.call("POST", "me/shelves", cookie, asked).await;
        assert!(made.status < 300, "{}", made.body);
        made.body["id"].as_str().unwrap().to_owned()
    }

    async fn shared_with(&self, cookie: &str) -> Vec<String> {
        let shelves = self.house.call("GET", "me/shelves", cookie, Value::Null).await;
        assert_eq!(shelves.status, 200, "{}", shelves.body);
        named(&shelves.body["shared"], "name")
    }
}

fn named(list: &Value, field: &str) -> Vec<String> {
    let rows = list.as_array().unwrap();
    rows.iter().map(|row| row[field].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn the_owner_arranges_home_without_a_kavita() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    home.owner_asks("GET", "admin/home", Value::Null).await;
    let date = json!({ "title": "Harbour week", "starts": "2027-12-01", "ends": "2027-12-07", "words": ["harbour"] });
    let dated = home.owner_asks("POST", "admin/home/dates", date).await;
    assert!(dated.to_string().contains("Harbour week"), "{dated}");
}

#[tokio::test]
async fn the_hourly_round_prepares_home_without_a_kavita() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let days = "SELECT count(*) FROM home_edition";
    assert_eq!(home.house.count(days), 0);
    home::run(&home.house.server).await.unwrap();
    assert_eq!(home.house.count(days), 2, "today and tomorrow");
}

#[tokio::test]
async fn curators_are_chosen_among_the_readers_there_are_now() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    home.enroll("ada").await;
    home.enroll("bea").await;
    let (ada, bea) = (home.id("ada"), home.id("bea"));
    home.turn_off("bea");
    let listed = home.owner_asks("GET", "admin/curator-grants", Value::Null).await;
    assert_eq!(named(&listed, "id"), std::slice::from_ref(&ada));
    let path = format!("admin/curator-grants/{ada}");
    let granted = home.owner_asks("PUT", &path, json!({ "curator": true })).await;
    assert_eq!(granted["curator"], json!(true));
    let gone = format!("admin/curator-grants/{bea}");
    let refused = home
        .house
        .call("PUT", &gone, &home.house.owner, json!({ "curator": true }))
        .await;
    assert_eq!(refused.body["code"], "provider_reader_not_found", "{}", refused.body);
}

#[tokio::test]
async fn the_owner_sees_the_ai_usage_of_every_reader_there_is_now() {
    let kavita = FakeKavita::start().unwrap();
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    for name in ["ada", "bea", "carl"] {
        home.enroll(name).await;
    }
    home.turn_off("carl");
    let listed = home.owner_asks("GET", "admin/intelligence/usage", Value::Null).await;
    assert_eq!(named(&listed, "name"), ["ada", "bea"]);
    home.main_library("ada", &kavita, &OWNER);
    let listed = home.owner_asks("GET", "admin/intelligence/usage", Value::Null).await;
    assert_eq!(named(&listed, "name"), ["ada", "bea"], "beside a Kavita");
}

#[tokio::test]
async fn a_book_a_folder_reader_is_in_the_middle_of_is_kept() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    home.starts("ada", &ada, "The Lantern Road").await;
    evict(&home.house.server, None).await;
    assert_eq!(home.let_go(), 0);
    home.turn_off("ada");
    evict(&home.house.server, None).await;
    assert_eq!(home.let_go(), 1, "nobody is reading it any more");
}

#[tokio::test]
async fn a_shared_shelf_reaches_the_others_and_shows_only_what_they_may_see() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    home.library("Hers", "The Glass Orchard", Some(&home.id("ada")));
    let shelf = home.shelf(&ada, "By the sea", true).await;
    let kept = home.shelf(&ada, "Only mine", false).await;
    let books: Vec<String> = home.books(&ada).await.into_iter().map(|(_, id)| id).collect();
    assert_eq!(books.len(), 3);
    let path = format!("me/shelves/{shelf}/books");
    let filled = home.house.call("POST", &path, &ada, json!({ "add": books })).await;
    assert_eq!(filled.status, 200, "{}", filled.body);

    assert_eq!(home.shared_with(&bea).await, ["By the sea"]);
    home.only_sees("bea", &[&attic]);
    let opened = home
        .house
        .call("GET", &format!("books?shelf={shelf}"), &bea, Value::Null)
        .await;
    assert_eq!(named(&opened.body["books"], "title"), ["The Lantern Road"]);
    let hidden = home
        .house
        .call("GET", &format!("me/shelves/{kept}"), &bea, Value::Null)
        .await;
    assert_eq!(hidden.body["code"], "shelf_not_found", "{}", hidden.body);

    home.turn_off("ada");
    assert!(
        home.shared_with(&bea).await.is_empty(),
        "the reader who shared it is gone"
    );
}

#[tokio::test]
async fn a_shelf_shared_from_the_folders_shows_beside_a_kavita() {
    let kavita = FakeKavita::start().unwrap();
    let (home, ()) = Shelves::reaching(|house| {
        std::sync::Arc::get_mut(&mut house.server)
            .unwrap()
            .config
            .identity
            .allow_http = true;
    });
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    home.main_library("ada", &kavita, &OWNER);
    home.shelf(&ada, "From Kavita", true).await;
    home.shelf(&bea, "From the attic", true).await;
    assert_eq!(home.shared_with(&ada).await, ["From the attic"]);
    assert_eq!(home.shared_with(&bea).await, ["From Kavita"]);
}

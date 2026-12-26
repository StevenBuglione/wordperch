use std::sync::Arc;

use serde_json::{Value, json};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::OWNER;

use super::{KEPT_OUT, Key, Kind, Shelves, answered};
use crate::api::browse::tests::linked::{bind, connect};

const NOTHING: &[String] = &[];

impl Shelves {
    async fn makes_limited(&self, cookie: &str, libraries: &[&str]) -> Key {
        let asked = json!({ "label": "Script", "scopes": ["library:read"], "libraries": libraries });
        self.made(cookie, Kind::Script, "me/keys", asked).await
    }

    async fn libraries_of(&self, key: &Key) -> Vec<String> {
        let listed = answered(self.sends("GET", "/api/v2/books", &key.sent, Value::Null).await).unwrap();
        let libraries = listed["libraries"].as_array().unwrap();
        let mut found: Vec<String> = libraries
            .iter()
            .map(|library| library.as_str().unwrap().to_owned())
            .collect();
        found.sort();
        found
    }

    async fn offered(&self, cookie: &str) -> Vec<(String, String)> {
        let page = self.house.call("GET", "me/keys", cookie, Value::Null).await;
        assert_eq!(page.status, 200, "{}", page.body);
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let libraries = page.body["libraries"].as_array().unwrap();
        let mut offered: Vec<(String, String)> = libraries.iter().map(|l| (text(&l["name"]), text(&l["id"]))).collect();
        offered.sort();
        offered
    }

    pub(super) fn beside_kavita() -> (Self, (FakeKavita, FakeKavita)) {
        Self::reaching(|house| {
            let north = connect(house);
            Arc::get_mut(&mut house.server).unwrap().config.identity.allow_http = true;
            (north, FakeKavita::start().unwrap())
        })
    }
}

#[tokio::test]
async fn a_limited_key_opens_only_its_folders() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let mine = home.library("Mine", "The Paper Boat", Some(&home.id("ada")));
    let hers = home.library("Hers", "The Glass Orchard", Some(&home.id("bea")));
    let (iron, boat) = (
        home.book(&ada, "The Iron Gate").await,
        home.book(&ada, "The Paper Boat").await,
    );
    let glass = home.book(&bea, "The Glass Orchard").await;

    let key = home.makes_limited(&ada, &[&attic]).await;
    assert_eq!(home.finds(&key).await.unwrap(), ["The Lantern Road"]);
    assert_eq!(home.opens(&key, &iron).await, KEPT_OUT);
    assert_eq!(home.opens(&key, &boat).await, KEPT_OUT);
    let own = home.makes_limited(&ada, &[&mine]).await;
    assert_eq!(home.finds(&own).await.unwrap(), ["The Paper Boat"]);
    let reaching = home.makes_limited(&ada, &[&hers]).await;
    assert_eq!(home.finds(&reaching).await.unwrap(), NOTHING);
    assert_eq!(home.opens(&reaching, &glass).await, KEPT_OUT);

    home.only_sees("ada", &[&cellar]);
    assert_eq!(home.finds(&key).await.unwrap(), NOTHING, "the owner hid the attic");
    assert_eq!(home.shown(&ada).await, ["The Iron Gate", "The Paper Boat"]);
}

#[tokio::test]
async fn using_a_limited_key_leaves_the_readers_own_shelves_alone() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let key = home.makes_limited(&ada, &[&attic]).await;
    home.shown(&ada).await;
    let synced = "SELECT max(finished_at)*1000+count(*) FROM catalog_sync";
    home.change("UPDATE catalog_sync SET finished_at=7", []);
    let before = home.house.count(synced);
    for _ in 0..2 {
        assert_eq!(home.finds(&key).await.unwrap(), ["The Lantern Road"]);
        assert_eq!(home.shown(&ada).await, ["The Iron Gate", "The Lantern Road"]);
    }
    assert_eq!(home.house.count(synced), before);
}

#[tokio::test]
async fn a_limited_key_gains_no_library_from_another_server() {
    let (home, (_north, kavita)) = Shelves::beside_kavita();
    let attic = home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let id = home.id("ada");
    home.main_library("ada", &kavita, &OWNER);
    home.waits_for(&ada, "The Iron Key").await;
    let first = home.makes_limited(&ada, &["1"]).await;
    let alone = home.finds(&first).await.unwrap();
    assert_eq!(home.libraries_of(&first).await, ["Fiction"]);

    bind(&home.house, &id, &OWNER);
    home.shown(&ada).await;
    assert_eq!(home.libraries_of(&first).await, ["Fiction"]);
    assert_eq!(home.finds(&first).await.unwrap(), alone);
    let lantern = home.book(&ada, "The Lantern Road").await;
    assert_eq!(home.opens(&first, &lantern).await, KEPT_OUT);

    let north = home.makes_limited(&ada, &["@north/1"]).await;
    assert_eq!(home.libraries_of(&north).await, ["Fiction"]);
    let folder = home.makes_limited(&ada, &[&attic]).await;
    assert_eq!(home.libraries_of(&folder).await, ["Attic"]);
}

#[tokio::test]
async fn a_linked_library_never_passes_for_kavitas_with_the_same_number() {
    let (home, (_north, _kavita)) = Shelves::beside_kavita();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    bind(&home.house, &home.id("ada"), &OWNER);
    let key = home.makes_limited(&ada, &["1"]).await;
    assert_eq!(home.finds(&key).await.unwrap(), NOTHING);
    let both = home.makes_limited(&ada, &["1", "@north/2"]).await;
    assert_eq!(home.libraries_of(&both).await, ["Archive"]);
}

#[tokio::test]
async fn the_key_page_offers_every_library_the_reader_has() {
    let (home, (_north, kavita)) = Shelves::beside_kavita();
    let attic = home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let mine = home.library("Mine", "The Paper Boat", Some(&home.id("ada")));
    home.main_library("ada", &kavita, &OWNER);
    bind(&home.house, &home.id("ada"), &OWNER);
    let named = |name: &str, id: &str| (name.to_owned(), id.to_owned());
    let every = [
        named("Archive", "2"),
        named("Archive", "@north/2"),
        named("Attic", &attic),
        named("Fiction", "1"),
        named("Fiction", "@north/1"),
        named("Mine", &mine),
    ];
    assert_eq!(home.offered(&ada).await, every);
    assert_eq!(home.offered(&bea).await, [named("Attic", &attic)]);
}

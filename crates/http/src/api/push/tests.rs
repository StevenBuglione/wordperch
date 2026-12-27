use serde_json::{Value, json};
use wordperch_core::language::Language;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{READER, RESTRICTED};

use super::{Reach, reach, round};
use crate::api::browse::tests::linked::{bind, connect};
use crate::api::catalog::tests::Shelves;
use crate::api::signed_in::tests::From;

const TABLET: From<'static> = From::App("tablet", "iPad");

impl Shelves {
    async fn rounds(&self) -> (i64, usize) {
        assert!(round(&self.house.server).await.is_ok());
        (self.phones(), self.relay.seen().len())
    }

    async fn news(&self, name: &str) -> Vec<String> {
        let Ok(Reach::Inbox(inboxes)) = reach(&self.house.server, &self.id(name)).await else {
            panic!("{name}'s library did not open");
        };
        let items = inboxes.into_iter().flat_map(|(_, inbox)| inbox.items);
        let mut titles: Vec<String> = items.map(|item| item.title).collect();
        titles.sort();
        titles
    }

    fn message(&self, name: &str) {
        let id = self.id(name);
        self.change(
            "INSERT INTO reader_inbox_item(id,principal_id,kind,title,body,source,created_at)
             VALUES('m1',?,'admin','Hello','From your server','note:1',5)",
            [&id],
        );
        self.change(
            "INSERT INTO reader_preference(principal_id,name,value,updated_at) VALUES(?,'notify.admin','phone',1)",
            [&id],
        );
    }
}

#[tokio::test]
async fn a_reader_with_only_a_folder_library_is_told_and_keeps_their_phone() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    home.phone("ada", &ada).await;
    assert_eq!(home.books(&ada).await.len(), 1, "the app shows the book");

    assert!(round(&home.house.server).await.is_ok());

    assert_eq!(home.phones(), 1, "the phone is still registered");
    assert_eq!(home.relay.seen().len(), 1, "the phone was told");
    assert_eq!(home.rounds().await, (1, 1), "and only once");
}

#[tokio::test]
async fn a_reader_with_only_a_library_of_their_own_is_told() {
    let home = Shelves::new();
    let ada = home.enroll("ada").await;
    home.library("Hers", "The Glass Orchard", Some(&home.id("ada")));
    home.phone("ada", &ada).await;
    home.message("ada");
    assert_eq!(
        home.news("ada").await,
        ["Hello"],
        "nobody is told of a book they added themselves"
    );
    assert_eq!(home.rounds().await, (1, 1));
}

#[tokio::test]
async fn nobody_is_told_of_a_book_in_a_library_they_may_not_see() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    home.library("Hers", "The Glass Orchard", Some(&home.id("bea")));
    for (name, cookie) in [("ada", &ada), ("bea", &bea)] {
        home.books(cookie).await;
        home.phone(name, cookie).await;
    }
    assert_eq!(home.news("ada").await.len(), 2);
    home.only_sees("ada", &[&attic]);
    assert_eq!(home.news("ada").await, ["The Lantern Road is in your library"]);
    home.only_sees("ada", &[]);
    home.only_sees("bea", &[]);
    assert_eq!(home.news("bea").await, Vec::<String>::new());
    assert_eq!(
        home.rounds().await,
        (2, 0),
        "hiding every library keeps the phones and tells nothing"
    );
}

#[tokio::test]
async fn an_age_limit_from_one_library_holds_for_the_folders_and_an_outage_keeps_the_phone() {
    let (home, north) = Shelves::reaching(connect);
    home.library("Attic", "The Lantern Road", None);
    home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let id = home.id("ada");
    bind(&home.house, &id, &RESTRICTED);
    home.books(&ada).await;
    home.rate("The Lantern Road", 16);
    home.rate("The Iron Gate", 6);
    assert_eq!(home.news("ada").await, ["The Iron Gate is in your library"]);
    home.change(
        "INSERT OR REPLACE INTO catalog_sync(principal_id,connection_id,started_at,finished_at,series_total,series_done,age_rating,include_unrated)
         VALUES(?,'member-north',1,2,1,1,9,1)",
        [&id],
    );
    drop(north);
    assert_eq!(home.news("ada").await, ["The Iron Gate is in your library"]);
    home.only_sees("ada", &[]);
    home.phone("ada", &ada).await;
    assert_eq!(
        home.rounds().await,
        (1, 0),
        "the only library left can't be opened just now"
    );
}

#[tokio::test]
async fn a_kavita_that_is_away_or_refuses_the_reader_keeps_the_phone() {
    let home = Shelves::new();
    let main = FakeKavita::start().unwrap();
    let ada = home.enroll("ada").await;
    home.main_library("ada", &main, &READER);
    home.phone("ada", &ada).await;
    home.message("ada");
    assert_eq!(home.rounds().await, (1, 1));
    home.change("UPDATE push_device SET pushed_through=0", []);
    let (id, sealed) = (home.id("ada"), "UPDATE library_reader SET active=0 WHERE id=?");
    home.library("Attic", "The Lantern Road", None);
    drop(main);
    assert_eq!(
        home.rounds().await,
        (1, 1),
        "nothing is told until the main library answers"
    );
    home.only_sees("ada", &[]);
    home.change(sealed, [&id]);
    assert_eq!(
        home.rounds().await,
        (1, 1),
        "the server's Kavita no longer takes the reader's key"
    );
}

#[tokio::test]
async fn a_reader_who_is_turned_off_or_gone_loses_every_registration() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    for name in ["ada", "bea"] {
        let cookie = home.enroll(name).await;
        home.phone(name, &cookie).await;
    }
    home.turn_off("ada");
    assert_eq!(
        home.rounds().await,
        (1, 1),
        "only bea is told, and only her phone is kept"
    );
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM push_device WHERE device_id='phone-of-bea'"),
        1
    );
    assert!(matches!(reach(&home.house.server, "nobody").await, Ok(Reach::Gone)));
}

#[tokio::test]
async fn signing_out_one_device_ends_only_its_own_registration() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let phone = home.enroll("ada").await;
    home.phone("ada", &phone).await;
    let tablet = home.house.sign_in("ada", TABLET, "").await;
    home.change("DELETE FROM reader_preference", []);
    home.phone("ada", &tablet).await;
    home.change("UPDATE push_device SET device_id='tablet-of-ada'", []);
    home.change("DELETE FROM reader_preference", []);
    home.phone("ada", &phone).await;
    assert_eq!(home.phones(), 2);
    let device = home.house.device_named(&phone, "iPad").await;
    let ended = home
        .house
        .call("DELETE", &format!("me/devices/{device}"), &phone, Value::Null)
        .await;
    assert_eq!(ended.status, 204, "{}", ended.body);
    assert_eq!(home.rounds().await.0, 1);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM push_device WHERE device_id='phone-of-ada'"),
        1
    );
}

#[tokio::test]
async fn every_phone_is_told_in_the_language_its_app_was_last_in() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    home.phone("ada", &ada).await;
    let phone =
        |name: &str| json!({ "name": name, "transport": "relay", "endpoint": "b2".repeat(32), "form": "phone" });
    let (path, name) = ("me/push/spanish-phone", "Teléfono");
    let spoken = home.house.call_from(From::InSpanish, ("PUT", path), &ada, phone(name));
    assert_eq!(spoken.await.status, 204);
    let older = home.house.call_from(From::OldApp, ("PUT", path), &ada, phone(name));
    assert_eq!(older.await.status, 204, "an older app says none");
    let kept = |language: &str| {
        let sql = format!("SELECT count(*) FROM push_device WHERE language IS {language}");
        home.house.count(&sql)
    };
    assert_eq!(
        (kept("NULL"), kept("'es'")),
        (1, 1),
        "a phone that says nothing keeps its language"
    );

    let Ok(Reach::Inbox(inboxes)) = reach(&home.house.server, &home.id("ada")).await else {
        panic!("the library did not open");
    };
    let told: Vec<(Language, &str)> = inboxes
        .iter()
        .flat_map(|(language, inbox)| inbox.items.iter().map(|item| (*language, item.title.as_str())))
        .collect();
    assert_eq!(
        told,
        [
            (Language::English, "The Lantern Road is in your library"),
            (Language::Spanish, "The Lantern Road está en tu biblioteca"),
        ]
    );
    home.change("UPDATE push_device SET pushed_through=0", []);
    assert_eq!(home.rounds().await, (2, 2), "both phones are told");
}

#[tokio::test]
async fn a_phone_that_lost_its_language_in_an_older_version_has_it_again_once_its_app_opens() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let opens = || async {
        let phone = json!({ "name": "Phone", "transport": "relay", "endpoint": "b2".repeat(32), "form": "phone" });
        let asked = ("PUT", "me/push/phone-of-ada");
        let answer = home.house.call_from(From::InSpanish, asked, &ada, phone).await;
        assert_eq!(answer.status, 204, "{}", answer.body);
    };
    let told = || async {
        let Ok(Reach::Inbox(inboxes)) = reach(&home.house.server, &home.id("ada")).await else {
            panic!("the library did not open");
        };
        let titles = inboxes.into_iter().flat_map(|(_, inbox)| inbox.items);
        titles.map(|item| item.title).collect::<Vec<_>>()
    };
    opens().await;
    assert_eq!(told().await, ["The Lantern Road está en tu biblioteca"]);
    home.change("UPDATE push_device SET language=NULL", []);
    assert_eq!(told().await, ["The Lantern Road is in your library"]);
    opens().await;
    assert_eq!(told().await, ["The Lantern Road está en tu biblioteca"]);
    assert_eq!(home.phones(), 1);
}

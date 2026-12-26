use serde_json::{Value, json};
use wordperch_testkit::library::data::OWNER;

use super::{ATTIC, DEN, pair};
use crate::api::browse::tests::linked::{bind, connect};
use crate::api::catalog::tests::Shelves;
use crate::api::signed_in::tests::Reply;

struct Open {
    edition: String,
    href: String,
}

impl Shelves {
    async fn reads(&self, cookie: &str, title: &str) -> Open {
        let books = self.books(cookie).await;
        let book = books.into_iter().find(|(known, _)| known == title).unwrap().1;
        let opened = self.prepares(cookie, &book).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        let edition = opened.body["editionId"].as_str().unwrap().to_owned();
        let first = "SELECT href FROM reading_resource WHERE edition_id=? AND length(text)>9 ORDER BY rowid LIMIT 1";
        let href = self.house.db.query_row(first, [&edition], |row| row.get(0)).unwrap();
        Open { edition, href }
    }

    async fn sends_to(&self, device: &str, cookie: &str, open: &Open) -> Reply {
        let place = json!({ "deviceId": device, "href": open.href, "offset": 4 });
        let path = format!("editions/{}/display", open.edition);
        self.house.call("POST", &path, cookie, place).await
    }

    async fn on_tv(&self, tv: &str) -> Reply {
        self.house.call("GET", "display/reading", tv, Value::Null).await
    }
}

#[tokio::test]
async fn a_tv_follows_the_phone_in_the_folders() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let tv = pair(&home.house, &ada, (DEN, "Den", 't'));
    let open = home.reads(&ada, "The Lantern Road").await;
    assert_eq!(home.on_tv(&tv).await.status, 204);
    let sent = home.sends_to(DEN, &ada, &open).await;
    assert_eq!(sent.status, 200, "{}", sent.body);
    let shown = home.on_tv(&tv).await;
    assert_eq!(
        (shown.status, &shown.body["title"]),
        (200, &json!("The Lantern Road")),
        "{}",
        shown.body
    );

    home.only_sees("ada", &[&cellar]);
    assert_eq!(home.on_tv(&tv).await.status, 404, "the owner hid the book");
    home.turn_off("ada");
    assert_eq!(home.on_tv(&tv).await.status, 401);
}

#[tokio::test]
async fn a_tv_follows_the_phone_in_a_linked_library() {
    let (home, _north) = Shelves::reaching(connect);
    let ada = home.enroll("ada").await;
    bind(&home.house, &home.id("ada"), &OWNER);
    let tv = pair(&home.house, &ada, (DEN, "Den", 't'));
    let open = home.reads(&ada, "Riverside Tales").await;
    let sent = home.sends_to(DEN, &ada, &open).await;
    assert_eq!(sent.status, 200, "{}", sent.body);
    let shown = home.on_tv(&tv).await;
    assert_eq!(shown.status, 200, "{}", shown.body);
}

#[tokio::test]
async fn a_tv_never_follows_another_readers_phone() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let den = pair(&home.house, &ada, (DEN, "Den", 't'));
    let attic = pair(&home.house, &bea, (ATTIC, "Attic", 'u'));
    let hers = home.reads(&bea, "The Lantern Road").await;
    let refused = home.sends_to(DEN, &bea, &hers).await;
    assert_eq!(refused.body["code"], "display_not_found", "{}", refused.body);
    assert_eq!(home.on_tv(&den).await.status, 204);

    assert_eq!(home.sends_to(ATTIC, &bea, &hers).await.status, 200);
    assert_eq!(home.on_tv(&attic).await.status, 200);
    assert_eq!(home.on_tv(&den).await.status, 204);
    home.change(
        "UPDATE display_reader_session SET device_id=? WHERE device_id=?",
        [DEN, ATTIC],
    );
    assert_eq!(
        home.on_tv(&den).await.status,
        204,
        "a phone that isn't the TV's reader's"
    );
    home.change(
        "UPDATE display_reader_session SET device_id=? WHERE device_id=?",
        [ATTIC, DEN],
    );
    home.change(
        "UPDATE display_device SET principal_id=? WHERE id=?",
        [&home.id("ada"), ATTIC],
    );
    assert_eq!(home.on_tv(&attic).await.status, 204, "the TV went to somebody else");
}

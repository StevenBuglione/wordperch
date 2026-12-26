use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use crate::api::catalog::tests::Shelves;

const DAY: i64 = 86_400;

impl Shelves {
    fn pairs_a_tv(&self, name: &str) -> String {
        let tv = format!("{name:t<43}");
        let id = self.id(name);
        self.change(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             VALUES(?,?,'Den',?,9999999999,5)",
            params![format!("tv-of-{id}"), id, verifier(&tv).as_slice()],
        );
        format!("wordperch-display={tv}")
    }

    async fn history(&self, path: &str, cookie: &str) -> Value {
        let reply = self.house.call("GET", path, cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    async fn changes_a_finish(&self, cookie: &str, change: Value) -> (u16, Value) {
        let reply = self.house.call("POST", "me/stats/finishes", cookie, change).await;
        (reply.status, reply.body)
    }
}

#[tokio::test]
async fn a_readers_history_shows_to_them_and_their_tv_and_to_no_one_else() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let (ada, bea) = (home.enroll("ada").await, home.enroll("bea").await);
    let (her_tv, their_tv) = (home.pairs_a_tv("ada"), home.pairs_a_tv("bea"));
    let lantern = home.books(&ada).await[0].1.clone();
    let (first, second) = (now() - 400 * DAY, now() - 3 * DAY);
    home.change(
        "INSERT INTO reader_reading_time(principal_id,book_id,hour,millis,words) VALUES(?,?,?,1800000,7200)",
        params![home.id("ada"), lantern, now() / 3600],
    );
    for at in [first, second] {
        let (status, body) = home
            .changes_a_finish(&ada, json!({ "bookId": lantern, "to": at }))
            .await;
        assert_eq!(status, 200, "{body}");
    }
    let goals = json!({ "booksPerYear": 12, "minutesPerDay": 20, "revision": 0 });
    let set = home.house.call("PUT", "me/stats/goals", &ada, goals).await;
    assert_eq!(set.status, 200, "{}", set.body);

    for (path, cookie) in [("me/stats", &ada), ("display/me/stats", &her_tv)] {
        let mine = home.history(path, cookie).await;
        let book = &mine["books"][0];
        assert_eq!(book["bookId"], lantern, "{path}");
        assert_eq!(book["finishes"], json!([first, second]), "{path}");
        assert_eq!(book["minutes"], 30, "{path}");
        assert_eq!(mine["goals"]["booksPerYear"], 12, "{path}");
    }
    for (path, cookie) in [("me/stats", &bea), ("display/me/stats", &their_tv)] {
        let theirs = home.history(path, cookie).await;
        assert_eq!(theirs["books"], json!([]), "{path}");
        assert_eq!(theirs["days"], json!([]), "{path}");
        assert_eq!(theirs["year"]["minutes"], 0, "{path}");
        assert_eq!(theirs["year"]["booksFinished"], 0, "{path}");
        assert!(theirs["goals"]["booksPerYear"].is_null(), "{path}: {theirs}");
    }
    let owner = home.house.call("GET", "me/stats", &home.house.owner, Value::Null).await;
    assert_eq!(owner.status, 401, "owning the server shows no reader's history");
}

#[tokio::test]
async fn a_reader_changes_only_their_own_finish_dates() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let (ada, bea) = (home.enroll("ada").await, home.enroll("bea").await);
    home.library("Mine", "The Paper Boat", Some(&home.id("ada")));
    let shelf = home.books(&ada).await;
    let id = |wanted: &str| shelf.iter().find(|(title, _)| title == wanted).unwrap().1.clone();
    let (lantern, boat) = (id("The Lantern Road"), id("The Paper Boat"));
    let (at, moved) = (now() - 9 * DAY, now() - 5 * DAY);
    assert_eq!(
        home.changes_a_finish(&ada, json!({ "bookId": lantern, "to": at }))
            .await
            .0,
        200
    );

    for change in [
        json!({ "bookId": lantern, "at": at }),
        json!({ "bookId": lantern, "at": at, "to": moved }),
    ] {
        let (status, body) = home.changes_a_finish(&bea, change).await;
        assert_eq!((status, &body["code"]), (422, &json!("invalid_finish")));
    }
    let (status, body) = home.changes_a_finish(&bea, json!({ "bookId": boat, "to": at })).await;
    assert_eq!(
        (status, &body["code"]),
        (404, &json!("book_not_found")),
        "it is only hers"
    );
    assert_eq!(
        home.changes_a_finish(&bea, json!({ "bookId": lantern, "to": moved }))
            .await
            .1["finishes"],
        json!([moved])
    );

    let (_, kept) = home
        .changes_a_finish(&ada, json!({ "bookId": lantern, "at": at, "to": moved + 1 }))
        .await;
    assert_eq!(kept["finishes"], json!([moved + 1]));
    let (_, none) = home
        .changes_a_finish(&ada, json!({ "bookId": lantern, "at": moved + 1 }))
        .await;
    assert_eq!(none["finishes"], json!([]));
    assert_eq!(
        home.history("me/stats", &bea).await["books"][0]["finishes"],
        json!([moved])
    );
}

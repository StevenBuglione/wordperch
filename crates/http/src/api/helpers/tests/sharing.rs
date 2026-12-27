use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_testkit::library::data::RESTRICTED;

use super::super::timer::round;
use super::{OPERATION, PATH, Shelves, ids};
use crate::api::browse::tests::linked::bind;
use crate::api::signed_in::tests::From;

const DEN: &str = "6f1c0000-0000-4000-8000-000000000001";

fn press(nth: u8) -> Value {
    json!({ "operationId": format!("{OPERATION}{nth}"), "rule": "pick" })
}

impl Shelves {
    async fn ben_joins_the_tv(&self) -> (String, String) {
        let house = &self.stocked.linked.house;
        let phone = house.enroll("ben", From::App("phone", "Test phone")).await;
        let ben: String = house
            .db
            .query_row(
                "SELECT id FROM library_reader WHERE id<>?",
                [&self.stocked.ada],
                |row| row.get(0),
            )
            .unwrap();
        bind(house, &ben, &RESTRICTED);
        let key = "b".repeat(43);
        self.stocked.run(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             VALUES('6f1c0000-0000-4000-8000-000000000002',?,'Den',?,9999999999,5)",
            params![ben, verifier(&key).as_slice()],
        );
        (phone, format!("wordperch-display={key}"))
    }
}

#[tokio::test]
async fn a_shared_tv_shows_the_helpers_of_the_one_who_reads_there() {
    let shelves = Shelves::new().await;
    shelves.stocked.pair_a_tv();
    let (_, bens_tv) = shelves.ben_joins_the_tv().await;
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    shelves.done("POST", &format!("{own}/press"), press(2)).await;
    shelves.done("PATCH", &own, json!({ "onTv": true })).await;
    let (_, home) = shelves.on_the_tv("GET", "display/home", Value::Null).await;
    assert_eq!(home["helpers"]["cards"][0]["name"], "Sunday pick");

    let (status, home) = shelves.as_reader(&bens_tv, "GET", "display/home").await;
    assert_eq!((status, home.get("helpers")), (200, None));
    let house = &shelves.stocked.linked.house;
    let there = format!("display/{own}/press");
    let pressed = house.call("POST", &there, &bens_tv, press(3)).await;
    assert_eq!(
        (pressed.status, &pressed.body["code"]),
        (404, &json!("helper_not_found"))
    );
    assert_eq!(shelves.count("helper_run"), 1);
}

#[tokio::test]
async fn a_helper_keeps_working_while_its_reader_rests_on_the_tv_and_shows_nothing_there() {
    let shelves = Shelves::new().await;
    shelves.stocked.pair_a_tv();
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    shelves.done("PATCH", &own, json!({ "onTv": true })).await;
    let asks = format!("devices/{DEN}/ask-first");
    shelves.done("PUT", &asks, json!({ "on": true })).await;
    let there = format!("display/{own}/press");
    let (home, _) = shelves.on_the_tv("GET", "display/home", Value::Null).await;
    let (pressed, _) = shelves.on_the_tv("POST", &there, press(2)).await;
    assert_eq!((home, pressed, shelves.count("helper_run")), (401, 401, 0));

    let db = &shelves.stocked.linked.house.db;
    let due: i64 = db
        .query_row("SELECT next_at FROM helper_due", [], |row| row.get(0))
        .unwrap();
    round(&shelves.stocked.linked.house.server, due).await.unwrap();
    assert_eq!(shelves.count("helper_run"), 1);
    let page = shelves.done("GET", &own, Value::Null).await;

    shelves.on_the_tv("POST", "display/turn", Value::Null).await;
    let answer = format!("devices/{DEN}/turn");
    shelves.done("PUT", &answer, json!({ "yes": true })).await;
    let (status, home) = shelves.on_the_tv("GET", "display/home", Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(ids(&home["helpers"]["cards"][0]["card"])[0], ids(&page["card"])[0]);
}

#[tokio::test]
async fn a_scripts_key_learns_nothing_of_a_readers_helpers() {
    let shelves = Shelves::new().await;
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    shelves.done("POST", &format!("{own}/press"), press(2)).await;
    let home = shelves.done("GET", "home", Value::Null).await;
    assert_eq!(home["helpers"]["cards"][0]["name"], "Sunday pick");

    let asked = json!({ "label": "Script", "scopes": ["library:read", "progress:read"] });
    let made = shelves.done("POST", "me/keys", asked).await;
    let key = format!("Bearer {}", made["secret"].as_str().unwrap());
    let house = &shelves.stocked.linked.house;
    let home = house.answered_with_key(&key, "GET", "home", "").await;
    assert_eq!((home.status, home.body.get("helpers")), (200, None));
    for path in [PATH.to_owned(), own.clone(), format!("{own}/history")] {
        let kept_out = house.answered_with_key(&key, "GET", &path, "").await;
        assert_eq!(
            (kept_out.status, &kept_out.body["code"]),
            (403, &json!("api_key_scope"))
        );
    }
}

use serde_json::{Value, json};

use super::{ATTIC, DEN, Duration, Instant, PHONE, Room, actions, pair, searching, settled};
use crate::api::signed_in::tests::Reply;

const BOOKS: &str = "display/books";

impl Room {
    async fn take(&self, tv: &str) -> Value {
        let reply = self.house.call("POST", "display/turn", tv, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    }

    async fn leave(&self, tv: &str) {
        assert_eq!(
            self.house.call("DELETE", "display/turn", tv, Value::Null).await.status,
            204
        );
    }

    async fn ask_first(&self, who: &str, device: &str, on: bool) -> Reply {
        let path = format!("devices/{device}/ask-first");
        self.house.call("PUT", &path, who, json!({ "on": on })).await
    }

    async fn answers(&self, who: &str, device: &str, yes: bool) -> u16 {
        let path = format!("devices/{device}/turn");
        self.house.call("PUT", &path, who, json!({ "yes": yes })).await.status
    }

    async fn asked(&self, who: &str) -> bool {
        self.screens(who, "").await.body["devices"][0]["asks"] == true
    }

    async fn joins(&self, id: &str, proof: &str) -> u16 {
        let path = format!("pairings/{id}/exchange");
        let proof = json!({ "proof": proof });
        self.house.call("POST", &path, "", proof).await.status
    }

    async fn reads(&self, tv: &str) -> u16 {
        self.house.call("GET", BOOKS, tv, Value::Null).await.status
    }
}

#[tokio::test]
async fn someone_who_wants_to_be_asked_shows_nothing_until_their_phone_says_yes() {
    let (room, ada) = Room::new().await;
    let bob = room.house.enroll("bob", PHONE).await;
    let bobs = pair(&room.house, &bob, (ATTIC, "Den", 'u'));
    assert_eq!((room.reads(&ada).await, room.reads(&bobs).await), (200, 200));

    assert_eq!(
        room.ask_first(&room.phone, ATTIC, true).await.status,
        404,
        "only bob may choose for bob"
    );
    assert_eq!(room.ask_first(&bob, ATTIC, true).await.status, 204);
    assert_eq!(
        room.reads(&bobs).await,
        401,
        "bob isn't on the TV now, so it rests at once"
    );
    assert_eq!(room.house.call("GET", "display", &bobs, Value::Null).await.status, 401);
    assert_eq!(room.reads(&ada).await, 200);

    let turn = room.take(&bobs).await;
    assert_eq!(
        (&turn["open"], &turn["refused"], &turn["askFirst"], &turn["reader"]),
        (&json!(false), &json!(false), &json!(true), &json!("bob"))
    );
    assert!(room.asked(&bob).await);
    assert!(!room.asked(&room.phone).await);
    assert_eq!(
        room.answers(&room.phone, ATTIC, true).await,
        404,
        "nobody answers for bob"
    );
    assert_eq!(room.answers(&bob, ATTIC, false).await, 204);
    assert!(!room.asked(&bob).await);
    assert_eq!(room.take(&bobs).await["refused"], true);
    assert_eq!(
        room.answers(&bob, ATTIC, true).await,
        404,
        "an old question can't be answered"
    );

    assert_eq!(room.take(&bobs).await["open"], false);
    assert_eq!(room.answers(&bob, ATTIC, true).await, 204);
    assert_eq!(room.take(&bobs).await["open"], true);
    assert_eq!(room.reads(&bobs).await, 200);

    room.leave(&bobs).await;
    assert_eq!(room.reads(&bobs).await, 401);
}

#[tokio::test]
async fn only_the_key_of_that_tv_takes_or_leaves_its_turn() {
    let (room, ada) = Room::new().await;
    room.shows(&ada, searching("")).await;
    let (name, key) = ada.split_once('=').unwrap();
    let other = format!("{name}={}", "z".repeat(key.len()));
    assert_ne!(other, ada);
    for stranger in ["", room.phone.as_str(), other.as_str()] {
        let taken = room.house.call("POST", "display/turn", stranger, Value::Null).await;
        assert_eq!((taken.status, &taken.body["code"]), (401, &json!("sign_in_required")));
        assert!(!taken.body.to_string().contains("ada"));
        room.house.call("DELETE", "display/turn", stranger, Value::Null).await;
    }
    assert_eq!(room.screens(&room.phone, "").await.body["devices"][0]["live"], true);
    assert_eq!(room.reads(&ada).await, 200);
}

#[tokio::test]
async fn leaving_the_tv_shows_on_the_phone_at_once_and_needs_no_phone_to_return() {
    let (room, ada) = Room::new().await;
    room.shows(&ada, searching("")).await;
    assert_eq!(room.screens(&room.phone, "").await.body["devices"][0]["live"], true);
    room.leave(&ada).await;
    assert_eq!(room.screens(&room.phone, "").await.body["devices"][0]["live"], false);
    assert_eq!(room.take(&ada).await["open"], true);
    assert_eq!(room.reads(&ada).await, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_asked_of_one_reader_never_reaches_the_next_or_waits_for_their_return() {
    let (room, ada) = Room::new().await;
    let bob = room.house.enroll("bob", PHONE).await;
    let bobs = pair(&room.house, &bob, (ATTIC, "Den", 'u'));
    let home = json!({ "mode": "home", "can": ["open", "show", "key", "text"] });
    room.shows(&ada, home.clone()).await;
    room.taken(&ada, "").await;
    let under_way = room.waits("display/commands?wait=2", &ada);
    settled().await;
    room.leave(&ada).await;
    room.shows(&bobs, home.clone()).await;
    let late = room.asks(&room.phone, DEN, "key:down").await;
    assert_eq!((late.status, &late.body["code"]), (409, &json!("display_not_on")));
    let (heard, _) = under_way.await.unwrap();
    assert_eq!((heard.status, actions(&heard.body)), (200, vec![]));

    room.take(&ada).await;
    room.shows(&ada, home.clone()).await;
    assert_eq!(room.asks(&room.phone, DEN, "key:down").await.status, 202);
    room.leave(&ada).await;
    assert!(
        actions(&room.taken(&bobs, "").await.body).is_empty(),
        "bob hears nothing of ada's"
    );
    let seen = room.screens(&bob, "").await;
    assert_eq!(seen.body["devices"].as_array().unwrap().len(), 1);
    room.take(&ada).await;
    room.shows(&ada, home).await;
    assert!(
        actions(&room.taken(&ada, "").await.body).is_empty(),
        "an old request isn't carried out on return"
    );
}

#[tokio::test]
async fn the_wish_waits_while_the_tv_still_shows_that_person() {
    let (room, ada) = Room::new().await;
    assert_eq!(room.ask_first(&room.phone, DEN, true).await.status, 204);
    assert_eq!(room.reads(&ada).await, 200);
    assert_eq!(room.screens(&room.phone, "").await.body["devices"][0]["askFirst"], true);
    room.leave(&ada).await;
    assert_eq!(room.reads(&ada).await, 401);
    assert_eq!(room.ask_first(&room.phone, DEN, false).await.status, 204);
    assert_eq!(room.reads(&ada).await, 200);
}

#[tokio::test]
async fn saying_yes_on_a_phone_adds_only_the_person_whose_phone_it_is() {
    let (room, _) = Room::new().await;
    let bob = room.house.enroll("bob", PHONE).await;
    let code = room
        .house
        .call("POST", "pairings", "", json!({ "name": "Den" }))
        .await
        .body;
    let (id, proof) = (code["id"].as_str().unwrap(), code["proof"].as_str().unwrap());
    let approve = format!("pairings/{id}/approve");
    let other = json!({ "code": code["code"], "reader": "ada" });
    assert_eq!(room.house.call("POST", &approve, &bob, other).await.status, 400);
    let yes = json!({ "code": code["code"], "askFirst": true });
    assert_eq!(room.house.call("POST", &approve, &bob, yes).await.status, 204);
    assert_eq!(room.joins(id, proof).await, 200);
    let bobs = room.screens(&bob, "").await.body;
    assert_eq!(
        (&bobs["devices"][0]["deviceId"], &bobs["devices"][0]["askFirst"]),
        (&json!(id), &json!(true))
    );
    let adas = room.screens(&room.phone, "").await.body;
    assert_eq!(adas["devices"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_open_phone_hears_of_its_first_tv_at_once_wherever_it_was_added() {
    let (room, _) = Room::new().await;
    let bob = room.house.enroll("bob", PHONE).await;
    let none = room.screens(&bob, "").await.body;
    assert_eq!(none["devices"], json!([]));
    let path = format!("devices/now?after={}&wait=25", none["version"].as_str().unwrap());
    let waiting = room.waits(&path, &bob);
    let code = room
        .house
        .call("POST", "pairings", "", json!({ "name": "Den" }))
        .await
        .body;
    let (id, proof) = (code["id"].as_str().unwrap(), code["proof"].as_str().unwrap());
    let yes = json!({ "code": code["code"], "askFirst": true });
    let approve = format!("pairings/{id}/approve");
    assert_eq!(room.house.call("POST", &approve, &bob, yes).await.status, 204);
    assert_eq!(
        room.screens(&bob, "").await.body,
        none,
        "a TV that hasn't joined isn't there yet"
    );
    let signed_in = room.house.call("GET", "me/devices", &bob, Value::Null).await;
    assert_eq!(
        (signed_in.status, signed_in.body.to_string().contains(id)),
        (200, false)
    );
    settled().await;
    assert!(!waiting.is_finished(), "a phone without a TV waits like any other");
    let joined = Instant::now();
    assert_eq!(room.joins(id, proof).await, 200);
    let (reply, heard) = waiting.await.unwrap();
    assert_eq!(reply.body["devices"][0]["deviceId"], json!(id));
    assert!(heard - joined < Duration::from_secs(10), "it was told, not timed out");
}

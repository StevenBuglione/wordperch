use serde_json::{Value, json};

use super::{ATTIC, DEN, Instant, PHONE, QUICK, Room, pair, settled};

impl Room {
    async fn lends(&self, who: &str, device: &str, on: bool) -> u16 {
        let path = format!("devices/{device}/ai");
        self.house.call("PUT", &path, who, json!({ "on": on })).await.status
    }

    fn pays(&self, name: &str) {
        self.house
            .db
            .execute(
                "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,created_at,updated_at)
                 SELECT lower(hex(randomblob(16))),id,'intelligence','openrouter','api_key',x'00',1,1
                 FROM library_reader WHERE name=?",
                [name],
            )
            .unwrap();
    }

    async fn both(&self, who: &str) -> (Value, Option<Value>) {
        let tv = &self.screens(who, "").await.body["devices"][0];
        (tv["ai"].clone(), tv.get("aiByUse").cloned())
    }

    async fn lent(&self, who: &str) -> Value {
        self.screens(who, "").await.body["devices"][0]["ai"].clone()
    }

    async fn agrees(&self, who: &str, wishes: Value) -> (String, Value) {
        let offer = json!({ "name": "Den" });
        let code = self.house.call("POST", "pairings", "", offer).await.body;
        let (id, proof) = (code["id"].as_str().unwrap(), code["proof"].as_str().unwrap());
        let seen = json!({ "code": code["code"] });
        let review = self.house.call("POST", "pairings/review", who, seen).await;
        assert_eq!(review.status, 200, "{}", review.body);
        let mut yes = wishes;
        yes["code"] = code["code"].clone();
        let approve = format!("pairings/{id}/approve");
        assert_eq!(self.house.call("POST", &approve, who, yes).await.status, 204);
        let proof = json!({ "proof": proof });
        let joined = self
            .house
            .call("POST", &format!("pairings/{id}/exchange"), "", proof)
            .await;
        assert_eq!(joined.status, 200, "{}", joined.body);
        (id.to_owned(), review.body)
    }
}

#[tokio::test]
async fn a_tv_from_before_keeps_the_account_until_its_reader_turns_it_off() {
    let (room, tv) = Room::new().await;
    assert_eq!(room.lent(&room.phone).await, json!(true));
    assert_eq!(room.taken(&tv, "").await.body["ai"], json!(true));
    let bob = room.house.enroll("bob", PHONE).await;
    assert_eq!(room.lends(&bob, DEN, false).await, 404, "only ada may choose for ada");
    assert_eq!(room.lends(&tv, DEN, false).await, 401, "a TV can't choose for itself");
    assert_eq!(room.lends(&room.phone, DEN, false).await, 204);
    assert_eq!(room.lent(&room.phone).await, json!(false));
    assert_eq!(room.taken(&tv, "").await.body["ai"], json!(false));
}

#[tokio::test]
async fn a_yes_says_whether_the_tv_may_use_the_account_and_an_older_apps_yes_does_not() {
    let (room, _) = Room::new().await;
    for (name, wishes, lent) in [
        ("bob", json!({ "ai": true }), true),
        ("cleo", json!({ "ai": false }), false),
        ("dan", json!({}), false),
        ("eve", json!({ "askFirst": true }), false),
        ("fay", json!({ "askFirst": true, "ai": true }), true),
    ] {
        let phone = room.house.enroll(name, PHONE).await;
        let (_, review) = room.agrees(&phone, wishes).await;
        assert_eq!(review["ai"], json!(false), "no account, so the switch starts off");
        assert_eq!(room.lent(&phone).await, json!(lent), "{name}");
    }
}

#[tokio::test]
async fn a_reader_without_ai_is_not_asked_about_it() {
    let (room, _) = Room::new().await;
    room.house
        .db
        .execute(
            "INSERT INTO reader_permission(principal_id,intelligence,updated_at) SELECT principal_id,0,1 FROM display_device",
            [],
        )
        .unwrap();
    let (_, review) = room.agrees(&room.phone, json!({})).await;
    assert_eq!(review.get("ai"), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_tv_and_an_open_phone_hear_of_the_switch_at_once() {
    let (room, tv) = Room::new().await;
    pair(&room.house, &room.phone, (ATTIC, "Attic", 'u'));
    let first = room.screens(&room.phone, "").await.body;
    let path = format!("devices/now?after={}&wait=25", first["version"].as_str().unwrap());
    let elsewhere = room.waits(&path, &room.phone);
    let waiting = room.waits("display/commands?wait=15", &tv);
    settled().await;
    assert!(!waiting.is_finished() && !elsewhere.is_finished());
    let turned = Instant::now();
    assert_eq!(room.lends(&room.phone, DEN, false).await, 204);
    let (heard, at) = waiting.await.unwrap();
    assert_eq!(heard.body["ai"], json!(false));
    assert!(at - turned < QUICK, "{:?}", at - turned);
    let (seen, at) = elsewhere.await.unwrap();
    let devices = seen.body["devices"].as_array().unwrap();
    let den = devices.iter().find(|tv| tv["deviceId"] == DEN).unwrap();
    assert_eq!(den["ai"], json!(false));
    assert!(at - turned < QUICK, "{:?}", at - turned);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_turned_between_two_requests_is_told_at_once() {
    let (room, tv) = Room::new().await;
    assert_eq!(room.taken(&tv, "").await.body["ai"], json!(true));
    assert_eq!(room.lends(&room.phone, DEN, false).await, 204);
    let asked = Instant::now();
    let (heard, at) = room.waits("display/commands?wait=15", &tv).await.unwrap();
    assert_eq!(heard.body["ai"], json!(false));
    assert!(at - asked < QUICK, "{:?}", at - asked);
    let waiting = room.waits("display/commands?wait=15", &tv);
    settled().await;
    assert!(!waiting.is_finished(), "what the TV has heard is not said again");
    assert_eq!(room.lends(&room.phone, DEN, true).await, 204);
    assert_eq!(waiting.await.unwrap().0.body["ai"], json!(true));
}

#[tokio::test]
async fn a_tv_added_beside_a_key_gets_the_plan_only_until_a_second_yes() {
    let (room, _) = Room::new().await;
    for (name, wishes, kept) in [
        ("bob", json!({ "ai": true }), (true, false)),
        ("cleo", json!({ "ai": true, "aiByUse": false }), (true, false)),
        ("dan", json!({ "ai": true, "aiByUse": true }), (true, true)),
        ("eve", json!({ "aiByUse": true }), (false, false)),
    ] {
        let phone = room.house.enroll(name, PHONE).await;
        room.pays(name);
        let (_, review) = room.agrees(&phone, wishes).await;
        assert_eq!(
            review["aiByUse"],
            json!(false),
            "the switch that costs money starts off"
        );
        let (ai, by_use) = room.both(&phone).await;
        assert_eq!((ai, by_use), (json!(kept.0), Some(json!(kept.1))), "{name}");
    }
}

#[tokio::test]
async fn a_tv_that_was_on_beside_a_key_stays_as_it_is_and_an_older_app_keeps_it_so() {
    let (room, tv) = Room::new().await;
    assert_eq!(room.both(&room.phone).await, (json!(true), None), "no key, no question");
    room.pays("ada");
    let all = (json!(true), Some(json!(true)));
    assert_eq!(room.both(&room.phone).await, all);
    assert_eq!(room.lends(&room.phone, DEN, true).await, 204);
    assert_eq!(room.both(&room.phone).await, all);
    assert_eq!(room.taken(&tv, "").await.body["aiByUse"], json!(true));
    assert_eq!(room.lends(&room.phone, DEN, false).await, 204);
    assert_eq!(room.lends(&room.phone, DEN, true).await, 204);
    assert_eq!(room.both(&room.phone).await, (json!(true), Some(json!(false))));
    assert_eq!(room.taken(&tv, "").await.body["aiByUse"], json!(false));
}

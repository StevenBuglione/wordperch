mod after_code;
mod appointed;
mod entrances;
mod roles;

use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_store::now;

use crate::api::access;
use crate::api::signed_in::tests::{From, House, PASSWORD};

const PHONE: From<'static> = From::App("phone", "Ada%E2%80%99s%20iPhone");
const SECOND: From<'static> = From::App("phone", "New%20phone");

struct Linked {
    house: House,
    phone: String,
    secret: String,
}

async fn linked() -> Linked {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let both = format!("{phone}; {}", house.owner);
    let access = house.call("GET", "me/admin", &both, Value::Null).await;
    assert_eq!(access.body["canLink"], true);
    let reply = house
        .call(
            "POST",
            "admin/link",
            &both,
            json!({ "password": PASSWORD, "deviceSecret": true }),
        )
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let secret = reply.body["deviceSecret"].as_str().unwrap().to_owned();
    Linked { house, phone, secret }
}

impl Linked {
    async fn open(&self, cookie: &str, proof: Value) -> (u16, String, Value) {
        let reply = self.house.call("POST", "me/admin/open", cookie, proof).await;
        (reply.status, reply.cookie, reply.body)
    }

    fn secret(&self) -> Value {
        json!({ "deviceSecret": self.secret })
    }

    async fn administers(&self, owner: &str) -> bool {
        let both = format!("{}; {owner}", self.phone);
        let reply = self.house.call("GET", "admin/readers", &both, Value::Null).await;
        reply.status == 200
    }
}

#[tokio::test]
async fn a_trusted_phone_opens_administration_without_a_terminal_code() {
    let home = linked().await;
    let access = home.house.call("GET", "me/admin", &home.phone, Value::Null).await;
    assert_eq!(
        (&access.body["linked"], &access.body["trusted"], &access.body["open"]),
        (&json!(true), &json!(true), &json!(false))
    );
    for proof in [home.secret(), json!({ "password": PASSWORD })] {
        let (status, owner, body) = home.open(&home.phone, proof).await;
        assert_eq!(status, 200, "{body}");
        assert!(owner.starts_with("wordperch-owner="));
        assert!(body["deviceSecret"].is_null());
        assert!(home.administers(&owner).await);
        let both = format!("{}; {owner}", home.phone);
        let glance = home.house.call("GET", "admin/glance", &both, Value::Null).await;
        assert_eq!(glance.body["devices"], 1, "{}", glance.body);
    }
    let longest = home
        .house
        .count("SELECT max(expiry) FROM admin_session WHERE verifier IN (SELECT verifier FROM admin_session_device)");
    assert!(longest <= now() + 3600);
}

#[tokio::test]
async fn administration_stays_closed_to_everyone_else() {
    let home = linked().await;
    let bob = home.house.enroll("bob", From::App("phone", "Bob")).await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    let tv = home.phone.replace("wordperch-reader", "wordperch-display");
    let key = home.house.owner_key().await;
    for (cookie, status) in [(&bob, 403), (&second, 403), (&tv, 401), (&String::new(), 401)] {
        for proof in [home.secret(), json!({ "password": PASSWORD })] {
            let (got, owner, _) = home.open(cookie, proof).await;
            assert_eq!((got, owner.as_str()), (status, ""));
        }
    }
    for (method, path) in [
        ("GET", "me/admin"),
        ("POST", "me/admin/account"),
        ("POST", "me/admin/open"),
        ("POST", "me/admin/passkey/challenge"),
        ("POST", "me/admin/passkey/open"),
        ("POST", "me/admin/request"),
        ("POST", "me/admin/request/finish"),
        ("GET", "me/admin/requests"),
        ("POST", "me/admin/requests/any"),
        ("POST", "admin/link"),
        ("DELETE", "admin/link"),
        ("GET", "admin/trusted-devices"),
        ("DELETE", "admin/trusted-devices/any"),
    ] {
        assert_eq!(
            home.house.with_key(&key, method, path, &home.phone).await,
            403,
            "{path}"
        );
        if method != "GET" {
            let both = format!("{}; {}", home.phone, home.house.owner);
            let reply = home.house.elsewhere(method, path, &both).await;
            assert_eq!((reply.status, reply.cookie.as_str()), (403, ""), "{path}");
        }
    }
    let link = json!({ "password": PASSWORD, "deviceSecret": true });
    let without_owner = home.house.call("POST", "admin/link", &bob, link.clone()).await;
    assert_eq!(without_owner.body["code"], "owner_required");
    let both = format!("{bob}; {}", home.house.owner);
    let elsewhere = home.house.call("POST", "admin/link", &both, link).await;
    assert_eq!(elsewhere.body["code"], "admin_linked_elsewhere");
}

async fn owns(house: &House, name: &str, cookies: &str) -> bool {
    let sent = Request::builder()
        .uri("/api/v2/me/voice/agents")
        .header(header::COOKIE, cookies)
        .body(Body::empty())
        .unwrap();
    let admitted = access::admit(&house.server, sent, access::Manner::Request)
        .await
        .unwrap();
    let (parts, _) = admitted.into_parts();
    let reader: String = house
        .db
        .query_row("SELECT id FROM library_reader WHERE name=?", [name], |row| row.get(0))
        .unwrap();
    crate::api::voice::private::owns(&house.server, &parts, &reader)
        .await
        .unwrap_or_else(|_| panic!("{reader}"))
}

#[tokio::test]
async fn an_administrator_is_offered_the_owners_voice_after_their_session_has_ended() {
    let home = linked().await;
    let bob = home.house.enroll("bob", From::App("phone", "Bob")).await;
    assert!(owns(&home.house, "ada", &home.phone).await);
    assert!(!owns(&home.house, "bob", &bob).await);
    assert!(owns(&home.house, "bob", &format!("{bob}; {}", home.house.owner)).await);

    let turn_on = json!({ "on": true, "agreed": "any" });
    let refused = home
        .house
        .call("PUT", "admin/voice/owner/any", &home.phone, turn_on)
        .await;
    assert_eq!(refused.body["code"], "owner_required", "being offered it opens nothing");
}

#[tokio::test]
async fn linking_takes_the_reading_account_password_again() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let both = format!("{phone}; {}", house.owner);
    let missing = house
        .call("POST", "admin/link", &both, json!({ "deviceSecret": true }))
        .await;
    assert_eq!(missing.body["code"], "invalid_account_request");
    let wrong = json!({ "password": "not the password at all", "deviceSecret": true });
    let refused = house.call("POST", "admin/link", &both, wrong).await;
    assert_eq!(refused.body["code"], "admin_proof_rejected");
    let access = house.call("GET", "me/admin", &both, Value::Null).await;
    assert_eq!(access.body["linked"], false);
}

#[tokio::test]
async fn a_trusted_phone_signs_the_others_out_without_a_password() {
    let home = linked().await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    let path = "me/devices/sign-out-others";
    for (phone, needed) in [(&home.phone, false), (&second, true)] {
        let listed = home.house.call("GET", "me/devices", phone, Value::Null).await;
        assert_eq!(listed.body["passwordToSignOutOthers"], needed);
    }
    assert_eq!(home.house.call("POST", path, &second, json!({})).await.status, 403);
    assert_eq!(home.house.call("POST", path, &home.phone, json!({})).await.status, 204);
    assert_eq!(home.house.call("GET", "me", &second, Value::Null).await.status, 401);
}

#[tokio::test]
async fn a_wrong_or_ambiguous_proof_is_refused_and_then_locked() {
    let home = linked().await;
    let both = json!({ "password": PASSWORD, "deviceSecret": home.secret });
    for unclear in [both, json!({})] {
        let (status, _, body) = home.open(&home.phone, unclear).await;
        assert_eq!((status, body["code"].as_str()), (422, Some("invalid_account_request")));
    }
    for _ in 0..5 {
        let (status, _, body) = home.open(&home.phone, json!({ "deviceSecret": "x".repeat(43) })).await;
        assert_eq!((status, body["code"].as_str()), (403, Some("admin_proof_rejected")));
    }
    let (status, _, body) = home.open(&home.phone, home.secret()).await;
    assert_eq!((status, body["code"].as_str()), (429, Some("admin_locked")));
}

#[tokio::test]
async fn attempts_are_limited_for_the_whole_server() {
    let home = linked().await;
    let mut last = 0;
    for _ in 0..40 {
        last = home.open("", home.secret()).await.0;
    }
    assert_eq!(last, 429);
}

#[tokio::test]
async fn a_trusted_phone_approves_a_new_one() {
    let home = linked().await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    let asked = home.house.call("POST", "me/admin/request", &second, Value::Null).await;
    let id = asked.body["id"].as_str().unwrap().to_owned();
    assert_eq!(asked.body["state"], "waiting");
    let notice = "SELECT count(*) FROM reader_inbox_item WHERE kind='security' AND source LIKE 'admin:%'";
    assert_eq!(home.house.count(notice), 1);
    let shown = home
        .house
        .call("GET", "me/admin/requests", &home.phone, Value::Null)
        .await;
    let request = &shown.body["requests"][0];
    assert_eq!(
        (&request["device"], &request["account"]),
        (&json!("New phone"), &json!("ada"))
    );
    let own = home.house.call("GET", "me/admin/requests", &second, Value::Null).await;
    assert_eq!(own.status, 403);
    let path = format!("me/admin/requests/{id}");
    let approve = |proof: Value| {
        let mut body = proof;
        body["decision"] = json!("approve");
        body
    };
    let finish = json!({ "id": id, "deviceSecret": true });
    for (cookie, body, code) in [
        (
            &second,
            approve(json!({ "password": PASSWORD })),
            "admin_device_not_trusted",
        ),
        (&home.phone, approve(json!({})), "invalid_account_request"),
        (
            &home.phone,
            approve(json!({ "password": "guess" })),
            "admin_proof_rejected",
        ),
    ] {
        let reply = home.house.call("POST", &path, cookie, body).await;
        assert_eq!(reply.body["code"], code);
    }
    let early = home
        .house
        .call("POST", "me/admin/request/finish", &second, finish.clone())
        .await;
    assert_eq!(early.body["code"], "admin_approval_waiting");
    let approved = home
        .house
        .call("POST", &path, &home.phone, approve(home.secret()))
        .await;
    assert_eq!(approved.status, 204);
    let taken = home
        .house
        .call("POST", "me/admin/request/finish", &second, finish.clone())
        .await;
    let secret = json!({ "deviceSecret": taken.body["deviceSecret"] });
    let again = home
        .house
        .call("POST", "me/admin/request/finish", &second, finish)
        .await;
    assert_eq!(again.body["code"], "admin_approval_expired");
    let (_, owner, _) = home.open(&second, secret).await;
    let here = format!("{second}; {owner}");
    let reply = home.house.call("GET", "admin/readers", &here, Value::Null).await;
    assert_eq!(reply.status, 200);
    assert!(
        !home.administers(&owner).await,
        "it opens nothing on the phone that approved it"
    );
}

#[tokio::test]
async fn it_is_not_me_signs_the_new_phone_out() {
    let home = linked().await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    let asked = home.house.call("POST", "me/admin/request", &second, Value::Null).await;
    let path = format!("me/admin/requests/{}", asked.body["id"].as_str().unwrap());
    let answer = json!({ "decision": "sign_out" });
    assert_eq!(home.house.call("POST", &path, &home.phone, answer).await.status, 204);
    let state = home.house.call("GET", "auth/session", &second, Value::Null).await;
    assert_eq!(state.body["state"], "signed_out_remotely");
}

#[tokio::test]
async fn the_admin_sees_trusted_devices_and_removes_one() {
    let home = linked().await;
    let (_, owner, _) = home.open(&home.phone, home.secret()).await;
    assert_eq!(
        home.house
            .call("GET", "admin/trusted-devices", &home.phone, Value::Null)
            .await
            .status,
        403
    );
    let both = format!("{}; {owner}", home.phone);
    let listed = home
        .house
        .call("GET", "admin/trusted-devices", &both, Value::Null)
        .await;
    assert_eq!(listed.body["account"], "ada");
    let device = &listed.body["devices"][0];
    assert_eq!(
        (&device["name"], &device["current"]),
        (&json!("Ada\u{2019}s iPhone"), &json!(true))
    );
    let path = format!("admin/trusted-devices/{}", device["id"].as_str().unwrap());
    assert_eq!(home.house.call("DELETE", &path, &both, Value::Null).await.status, 204);
    assert!(!home.administers(&owner).await);
    let (status, _, body) = home.open(&home.phone, home.secret()).await;
    assert_eq!((status, body["code"].as_str()), (403, Some("admin_device_not_trusted")));
}

#[tokio::test]
async fn signing_the_phone_out_closes_administration_on_it() {
    let home = linked().await;
    let (_, owner, _) = home.open(&home.phone, home.secret()).await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    assert!(home.administers(&owner).await);
    let id = home.house.device_named(&second, "Ada\u{2019}s iPhone").await;
    let ended = home
        .house
        .call("DELETE", &format!("me/devices/{id}"), &second, Value::Null)
        .await;
    assert_eq!(ended.status, 204);
    assert!(!home.administers(&owner).await);
    assert_eq!(home.house.count("SELECT count(*) FROM admin_trusted_device"), 0);
}

#[tokio::test]
async fn open_administration_counts_only_with_the_sign_in_that_opened_it() {
    let home = linked().await;
    let (_, owner, _) = home.open(&home.phone, home.secret()).await;
    assert!(home.administers(&owner).await);
    let bob = home.house.enroll("bob", From::App("phone", "Bob")).await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    let tv = home.phone.replace("wordperch-reader", "wordperch-display");
    for other in [
        String::new(),
        format!("{bob}; "),
        format!("{second}; "),
        format!("{tv}; "),
    ] {
        for path in ["admin/readers", "admin/backups", "admin/plugins"] {
            let reply = home
                .house
                .call("GET", path, &format!("{other}{owner}"), Value::Null)
                .await;
            assert_eq!((reply.status, &reply.body["code"]), (403, &json!("owner_required")));
        }
    }
    let ended = format!("UPDATE admin_session SET expiry={}", now());
    home.house.db.execute_batch(&ended).unwrap();
    assert!(!home.administers(&owner).await, "an hour later");
}

#[tokio::test]
async fn a_passkey_challenge_is_only_for_a_trusted_device() {
    let home = linked().await;
    let path = "me/admin/passkey/challenge";
    let challenge = home.house.call("POST", path, &home.phone, Value::Null).await;
    assert_eq!(challenge.body["options"]["userVerification"], "required");
    let second = home.house.sign_in("ada", SECOND, "").await;
    assert_eq!(home.house.call("POST", path, &second, Value::Null).await.status, 403);
    let forged = json!({ "ticket": challenge.body["ticket"], "credential": {} });
    let login = home
        .house
        .call("POST", "auth/passkeys/authenticate", "", forged.clone())
        .await;
    assert_eq!(login.cookie, "");
    let open = home
        .house
        .call("POST", "me/admin/passkey/open", &home.phone, forged)
        .await;
    assert_eq!((open.status, open.cookie.as_str()), (401, ""));
}

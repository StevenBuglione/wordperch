use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use super::{PHONE, SECOND};
use crate::api::signed_in::tests::{From, House, PASSWORD, Reply};

const TV: From<'static> = From::App("tv", "Living room");

pub(super) struct Kavita {
    pub(super) house: House,
    pub(super) phone: String,
}

pub(super) fn kavita_reader(house: &House, id: &str, name: &str, letter: &str) -> String {
    let token = letter.repeat(43);
    house
        .db
        .execute_batch(
            "INSERT OR IGNORE INTO library_connection(id,generation,base_url) VALUES('c1',1,'http://kavita.test');
             INSERT OR IGNORE INTO library_active_source VALUES(1,'c1');",
        )
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
             VALUES(?1,'c1',?1,?2,x'01',1)",
            params![id, name],
        )
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO reader_session VALUES(?,?,?)",
            params![verifier(&token).as_slice(), id, now() + 3600],
        )
        .unwrap();
    format!("wordperch-reader={token}")
}

pub(super) fn kavita() -> Kavita {
    let house = House::new();
    let phone = kavita_reader(&house, "r1", "Ada", "k");
    Kavita { house, phone }
}

pub(super) fn both(reader: &str, owner: &str) -> String {
    format!("{reader}; {owner}")
}

fn after_code() -> Value {
    json!({ "afterCode": true, "deviceSecret": true })
}

impl Kavita {
    pub(super) async fn redeem(&self, reader: &str, letter: &str, remember: bool) -> String {
        self.redeem_from(PHONE, reader, letter, remember).await
    }

    async fn redeem_from(&self, from: From<'_>, reader: &str, letter: &str, remember: bool) -> String {
        let code = letter.repeat(43);
        self.house
            .db
            .execute(
                "INSERT INTO bootstrap_challenge VALUES(1,?,?,0,1) ON CONFLICT(singleton) DO UPDATE SET
                 verifier=excluded.verifier,expiry=excluded.expiry,recovery=1,attempts=0",
                params![verifier(&code).as_slice(), now() + 900],
            )
            .unwrap();
        let claim = json!({ "code": code, "name": "Owner", "remember": remember });
        let reply = self.house.call_from(from, ("POST", "setup/claim"), reader, claim).await;
        assert_eq!(reply.status, 201, "{}", reply.body);
        assert!(reply.cookie.starts_with("wordperch-owner="));
        reply.cookie
    }

    async fn link(&self, cookies: &str, body: Value) -> Reply {
        self.house.call("POST", "admin/link", cookies, body).await
    }

    pub(super) async fn access(&self, cookies: &str) -> Value {
        self.house.call("GET", "me/admin", cookies, Value::Null).await.body
    }

    async fn refused(&self, cookies: &str, body: Value, code: &str) {
        let linked = self.house.count("SELECT count(*) FROM admin_account");
        assert_eq!(self.link(cookies, body).await.body["code"], code);
        assert_eq!(self.house.count("SELECT count(*) FROM admin_account"), linked);
    }

    pub(super) fn audited(&self, action: &str) -> i64 {
        self.house.count(&format!(
            "SELECT count(*) FROM installation_audit WHERE action='{action}'"
        ))
    }
}

#[tokio::test]
async fn one_code_makes_a_reader_without_a_password_the_admin_for_good() {
    let home = kavita();
    let before = home.access(&home.phone).await;
    assert_eq!(
        (&before["unclaimed"], &before["afterCode"], &before["password"]),
        (&json!(true), &json!(false), &json!(false))
    );
    let owner = home.redeem(&home.phone, "c", true).await;
    let here = both(&home.phone, &owner);
    let offered = home.access(&here).await;
    assert_eq!(
        (&offered["canLink"], &offered["afterCode"], &offered["linked"]),
        (&json!(true), &json!(true), &json!(false))
    );
    let linked = home.link(&here, after_code()).await;
    assert_eq!(linked.status, 200, "{}", linked.body);
    for action in ["recovery-completed", "admin-account-linked", "admin-device-trusted"] {
        assert_eq!(home.audited(action), 1, "{action}");
    }
    let later = home.access(&home.phone).await;
    assert_eq!(
        (&later["linked"], &later["trusted"], &later["open"], &later["unclaimed"]),
        (&json!(true), &json!(true), &json!(false), &json!(false))
    );
    let secret = json!({ "deviceSecret": linked.body["deviceSecret"] });
    let opened = home.house.call("POST", "me/admin/open", &home.phone, secret).await;
    assert_eq!(opened.status, 200, "{}", opened.body);
    let shown = home
        .house
        .call("GET", "admin/readers", &both(&home.phone, &opened.cookie), Value::Null)
        .await;
    assert_eq!(shown.status, 200);
}

#[tokio::test]
async fn a_code_links_once() {
    let home = kavita();
    let owner = home.redeem(&home.phone, "c", false).await;
    let here = both(&home.phone, &owner);
    assert_eq!(home.link(&here, after_code()).await.status, 200);
    let shown = home.access(&home.phone).await;
    assert_eq!((&shown["linked"], &shown["unclaimed"]), (&json!(true), &json!(false)));
    let undone = home.house.call("DELETE", "admin/link", &here, Value::Null).await;
    assert_eq!(undone.status, 204, "whoever holds the server's code may start over");
    assert_eq!(home.access(&here).await["afterCode"], false);
    home.refused(&here, after_code(), "admin_code_needed").await;
}

#[tokio::test]
async fn an_older_or_remembered_owner_session_links_nothing() {
    let home = kavita();
    let older = both(&home.phone, &home.house.owner);
    assert_eq!(home.access(&older).await["afterCode"], false);
    home.refused(&older, after_code(), "admin_code_needed").await;
    let first = home.redeem(&home.phone, "c", true).await;
    let second = home.redeem("", "d", true).await;
    home.refused(&both(&home.phone, &first), after_code(), "owner_required")
        .await;
    home.refused(&both(&home.phone, &second), after_code(), "admin_code_needed")
        .await;
}

#[tokio::test]
async fn a_stolen_sign_in_gains_nothing_from_the_owners_code() {
    let home = kavita();
    let bob = kavita_reader(&home.house, "r2", "Bob", "b");
    let owner = home.redeem(&home.phone, "c", false).await;
    assert_eq!(home.access(&home.phone).await["afterCode"], false);
    home.refused(&home.phone, after_code(), "owner_required").await;
    home.refused(&owner, after_code(), "sign_in_required").await;
    home.refused(&both(&bob, &owner), after_code(), "admin_code_needed")
        .await;
    let tv = home.phone.replace("wordperch-reader", "wordperch-display");
    home.refused(&both(&tv, &owner), after_code(), "sign_in_required").await;
    let here = both(&home.phone, &owner);
    let elsewhere = home.house.elsewhere("POST", "admin/link", &here).await;
    assert_eq!(elsewhere.status, 403);
    let key = home.house.owner_key_from(&owner).await;
    assert_eq!(home.house.with_key(&key, "POST", "admin/link", &here).await, 403);
    let linked = home.link(&here, after_code()).await;
    assert_eq!(linked.status, 200, "none of those used the code up: {}", linked.body);
    let copied = home
        .house
        .call(
            "POST",
            "me/admin/open",
            &home.phone,
            json!({ "deviceSecret": "x".repeat(43) }),
        )
        .await;
    assert_eq!(copied.body["code"], "admin_proof_rejected");
}

#[tokio::test]
async fn a_tv_signed_in_as_a_reader_opens_nothing_with_a_code() {
    let home = kavita();
    let seen = home
        .house
        .call_from(TV, ("GET", "me/devices"), &home.phone, Value::Null)
        .await;
    assert_eq!(seen.body["devices"][0]["kind"], "tv");
    let owner = home.redeem_from(TV, &home.phone, "c", false).await;
    let link = home
        .house
        .call_from(TV, ("POST", "admin/link"), &both(&home.phone, &owner), after_code())
        .await;
    assert_eq!(link.body["code"], "admin_code_needed");
    assert_eq!(home.house.count("SELECT count(*) FROM admin_account"), 0);
}

#[tokio::test]
async fn a_code_entered_while_someone_else_is_the_admin_does_not_hand_it_over() {
    let home = kavita();
    let carol = home.house.enroll("carol", SECOND).await;
    let password = json!({ "password": PASSWORD, "deviceSecret": true });
    let linked = home.link(&both(&carol, &home.house.owner), password.clone()).await;
    assert_eq!(linked.status, 200, "{}", linked.body);
    assert_eq!(home.access(&home.phone).await["unclaimed"], false);
    let owner = home.redeem(&home.phone, "c", false).await;
    let here = both(&home.phone, &owner);
    assert_eq!(home.access(&here).await["afterCode"], false);
    home.refused(&here, after_code(), "admin_code_needed").await;
    let second = both(&home.phone, &home.redeem(&home.phone, "d", false).await);
    assert_eq!(home.access(&second).await["afterCode"], true);
    let again = home
        .link(&both(&carol, second.split("; ").nth(1).unwrap()), password)
        .await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(home.access(&second).await["afterCode"], false);
    home.refused(&second, after_code(), "admin_linked_elsewhere").await;
}

#[tokio::test]
async fn a_phone_that_keeps_no_secret_needs_a_password_to_come_back() {
    let home = kavita();
    let ada = home.house.enroll("ada", PHONE).await;
    let owner = home.redeem(&home.phone, "c", false).await;
    let plain = json!({ "afterCode": true, "deviceSecret": false });
    home.refused(&both(&home.phone, &owner), plain.clone(), "admin_needs_password")
        .await;
    let owner = home.redeem(&ada, "d", false).await;
    let linked = home.link(&both(&ada, &owner), plain).await;
    assert_eq!(linked.status, 200, "{}", linked.body);
    assert!(linked.body["deviceSecret"].is_null());
    let opened = home
        .house
        .call("POST", "me/admin/open", &ada, json!({ "password": PASSWORD }))
        .await;
    assert_eq!(opened.status, 200);
}

#[tokio::test]
async fn a_link_uses_a_password_or_a_code_and_never_both() {
    let home = kavita();
    let ada = home.house.enroll("ada", PHONE).await;
    let here = both(&ada, &home.redeem(&ada, "c", false).await);
    for unclear in [
        json!({ "password": PASSWORD, "afterCode": true, "deviceSecret": true }),
        json!({ "afterCode": false, "deviceSecret": true }),
        json!({ "deviceSecret": true }),
    ] {
        home.refused(&here, unclear, "invalid_account_request").await;
    }
    let wrong = json!({ "password": "not the password at all", "deviceSecret": true });
    home.refused(&here, wrong, "admin_proof_rejected").await;
    let password = json!({ "password": PASSWORD, "deviceSecret": true });
    assert_eq!(home.link(&here, password).await.status, 200);
}

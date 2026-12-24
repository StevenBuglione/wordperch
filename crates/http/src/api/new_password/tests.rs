use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use crate::api::signed_in::tests::{From, House, PASSWORD};

const PHONE: From<'static> = From::App("phone", "Ada%E2%80%99s%20iPhone");
const SECOND: From<'static> = From::App("phone", "Old%20phone");
const FRESH: &str = "Nine lanterns over the harbour";
const PATH: &str = "me/password";

struct Home {
    house: House,
    phone: String,
    secret: String,
}

impl Home {
    async fn new() -> Self {
        let house = House::new();
        let phone = house.enroll("ada", PHONE).await;
        let both = format!("{phone}; {}", house.owner);
        let link = json!({ "password": PASSWORD, "deviceSecret": true });
        let linked = house.call("POST", "admin/link", &both, link).await;
        assert_eq!(linked.status, 200, "{}", linked.body);
        let secret = linked.body["deviceSecret"].as_str().unwrap().to_owned();
        Self { house, phone, secret }
    }

    async fn choose(&self, cookie: &str, proof: Value) -> (u16, Value) {
        choose(&self.house, cookie, proof).await
    }

    fn by_device(&self) -> Value {
        json!({ "newPassword": FRESH, "deviceSecret": self.secret })
    }
}

fn by_password(current: &str) -> Value {
    json!({ "newPassword": FRESH, "password": current })
}

async fn choose(house: &House, cookie: &str, proof: Value) -> (u16, Value) {
    let reply = house.call("POST", PATH, cookie, proof).await;
    assert_eq!(reply.cookie, "");
    (reply.status, reply.body)
}

async fn signs_in(house: &House, name: &str, password: &str) -> bool {
    let login = json!({ "username": name, "password": password });
    house.call("POST", "auth/wordperch", "", login).await.status == 200
}

async fn reads(house: &House, cookie: &str) -> u16 {
    house.call("GET", "me", cookie, Value::Null).await.status
}

fn audited(house: &House, action: &str) -> i64 {
    house
        .db
        .query_row(
            "SELECT count(*) FROM installation_audit WHERE action=?",
            [action],
            |row| row.get(0),
        )
        .unwrap()
}

fn pair_a_tv(house: &House, session: &str) {
    let token = session.split_once('=').unwrap().1;
    house
        .db
        .execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             SELECT '00000000-0000-4000-8000-000000000001',reader_id,'Living room',?,?,5
             FROM reader_session WHERE verifier=?",
            params![
                verifier(&"t".repeat(43)).as_slice(),
                now() + 1_000,
                verifier(token).as_slice()
            ],
        )
        .unwrap();
}

#[tokio::test]
async fn a_trusted_phone_chooses_a_new_password_when_the_old_one_is_forgotten() {
    let home = Home::new().await;
    let second = home.house.sign_in("ada", SECOND, "").await;
    pair_a_tv(&home.house, &home.phone);
    let (status, body) = home.choose(&home.phone, home.by_device()).await;
    assert_eq!(status, 200, "{body}");
    let recovery = body["recoveryCode"].as_str().unwrap();

    assert_eq!(reads(&home.house, &home.phone).await, 200);
    assert_eq!(reads(&home.house, &second).await, 401);
    let told = home.house.call("GET", "auth/session", &second, Value::Null).await;
    assert_eq!(told.body["state"], "signed_out_remotely");
    assert_eq!(home.house.count("SELECT count(*) FROM display_device"), 0);

    let access = home.house.call("GET", "me/admin", &home.phone, Value::Null).await;
    assert_eq!(
        (&access.body["trusted"], &access.body["deviceSecret"]),
        (&json!(true), &json!(true))
    );
    let open = json!({ "deviceSecret": home.secret });
    let opened = home.house.call("POST", "me/admin/open", &home.phone, open).await;
    assert_eq!(opened.status, 200, "{}", opened.body);

    assert!(!signs_in(&home.house, "ada", PASSWORD).await);
    assert!(signs_in(&home.house, "ada", FRESH).await);
    let recover = json!({ "username": "ada", "password": PASSWORD, "recoveryCode": recovery });
    let recovered = home.house.call("POST", "auth/recover", "", recover).await;
    assert_eq!(recovered.status, 200, "{}", recovered.body);
    assert_eq!(audited(&home.house, "account-password-changed"), 1);
}

#[tokio::test]
async fn any_reader_changes_a_password_they_know() {
    let home = Home::new().await;
    let bob = home.house.enroll("bob", PHONE).await;
    let tablet = home.house.sign_in("bob", From::App("tablet", "iPad"), "").await;
    let (status, body) = home.choose(&bob, by_password(PASSWORD)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(reads(&home.house, &bob).await, 200);
    assert_eq!(reads(&home.house, &tablet).await, 401);
    assert_eq!(reads(&home.house, &home.phone).await, 200);
    assert!(signs_in(&home.house, "bob", FRESH).await);
    assert!(signs_in(&home.house, "ada", PASSWORD).await);
}

#[tokio::test]
async fn nobody_else_can_choose_it() {
    let home = Home::new().await;
    let untrusted = home.house.sign_in("ada", SECOND, "").await;
    let bob = home.house.enroll("bob", PHONE).await;
    let expired = home.house.sign_in("ada", SECOND, "").await;
    let tv = home.phone.replace("wordperch-reader", "wordperch-display");
    let television = home.house.sign_in("ada", From::App("tv", "Living%20room"), "").await;
    home.house
        .db
        .execute(
            "UPDATE reader_session SET expiry=? WHERE verifier=?",
            params![now() - 1, verifier(expired.split_once('=').unwrap().1).as_slice()],
        )
        .unwrap();
    for (who, cookie, status, code) in [
        ("untrusted", &untrusted, 403, "admin_device_not_trusted"),
        ("another reader", &bob, 403, "permission_denied"),
        ("expired", &expired, 401, "sign_in_required"),
        ("signed out", &String::new(), 401, "sign_in_required"),
        ("paired TV", &tv, 401, "sign_in_required"),
        ("TV sign-in", &television, 403, "permission_denied"),
    ] {
        let (got, body) = home.choose(cookie, home.by_device()).await;
        assert_eq!((got, body["code"].as_str()), (status, Some(code)), "{who}");
    }
    for (who, cookie, status) in [
        ("expired", &expired, 401),
        ("signed out", &String::new(), 401),
        ("paired TV", &tv, 401),
        ("TV sign-in", &television, 403),
    ] {
        let (got, _) = home.choose(cookie, by_password(PASSWORD)).await;
        assert_eq!(got, status, "{who}");
    }
    let key = home.house.owner_key().await;
    assert_eq!(home.house.with_key(&key, "POST", PATH, &home.phone).await, 403);
    assert_eq!(home.house.with_key(&key, "POST", PATH, "").await, 403);
    assert_eq!(home.house.elsewhere("POST", PATH, &home.phone).await.status, 403);
    assert!(signs_in(&home.house, "ada", PASSWORD).await);
    assert_eq!(audited(&home.house, "account-password-changed"), 0);
}

#[tokio::test]
async fn one_clear_proof_and_a_good_password_are_needed() {
    let home = Home::new().await;
    for unclear in [
        json!({ "newPassword": FRESH }),
        json!({ "newPassword": FRESH, "password": PASSWORD, "deviceSecret": home.secret }),
    ] {
        let (status, body) = home.choose(&home.phone, unclear).await;
        assert_eq!((status, body["code"].as_str()), (422, Some("invalid_account_request")));
    }
    for weak in ["short", "aaaaaaaaaaaaaaaaaaaa"] {
        let sent = json!({ "newPassword": weak, "deviceSecret": home.secret });
        let (status, body) = home.choose(&home.phone, sent).await;
        assert_eq!((status, body["code"].as_str()), (422, Some("invalid_account_password")));
    }
    assert!(signs_in(&home.house, "ada", PASSWORD).await);
}

#[tokio::test]
async fn wrong_proofs_are_counted_locked_and_recorded_without_a_name() {
    let home = Home::new().await;
    let bob = home.house.enroll("bob", PHONE).await;
    let wrong = json!({ "newPassword": FRESH, "deviceSecret": "x".repeat(43) });
    for (cookie, refused, right) in [
        (&bob, by_password("not the password at all"), by_password(PASSWORD)),
        (&home.phone, wrong, home.by_device()),
    ] {
        for _ in 0..5 {
            let (status, body) = home.choose(cookie, refused.clone()).await;
            assert_eq!((status, body["code"].as_str()), (403, Some("admin_proof_rejected")));
        }
        let (status, body) = home.choose(cookie, right).await;
        assert_eq!((status, body["code"].as_str()), (429, Some("admin_locked")));
    }
    assert_eq!(audited(&home.house, "account-password-refused"), 10);
    let named = home.house.count(
        "SELECT count(*) FROM installation_audit WHERE action LIKE '%ada%' OR action LIKE '%bob%' OR action LIKE '% %'",
    );
    assert_eq!(named, 0);
}

#[tokio::test]
async fn attempts_are_limited_for_the_whole_server() {
    let home = Home::new().await;
    let mut last = 0;
    for _ in 0..40 {
        last = home.choose("", home.by_device()).await.0;
    }
    assert_eq!(last, 429);
}

async fn code_for(house: &House, name: &str) -> (u16, Value) {
    let reader: String = house
        .db
        .query_row(
            "SELECT principal_id FROM reader_account WHERE username=?",
            [name],
            |row| row.get(0),
        )
        .unwrap();
    let asked = json!({ "readerId": reader });
    let made = house
        .call("POST", "admin/account-invitations", &house.owner, asked)
        .await;
    (made.status, made.body)
}

fn with_code(name: &str, code: &Value) -> Value {
    json!({ "username": name, "password": FRESH, "invitation": code["code"] })
}

#[tokio::test]
async fn the_admin_lets_a_locked_out_reader_choose_a_new_password() {
    let home = Home::new().await;
    let bob = home.house.enroll("bob", PHONE).await;
    let id = home.house.call("GET", "me", &bob, Value::Null).await.body["id"].clone();
    let (status, code) = code_for(&home.house, "bob").await;
    assert_eq!((status, code["username"].as_str()), (200, Some("bob")));
    assert!(signs_in(&home.house, "bob", PASSWORD).await);

    let other = home
        .house
        .call("POST", "auth/enroll", "", with_code("ada", &code))
        .await;
    assert_eq!(other.status, 403);
    let used = home
        .house
        .call("POST", "auth/enroll", "", with_code("bob", &code))
        .await;
    assert_eq!(used.status, 200, "{}", used.body);
    assert!(used.body["recoveryCode"].is_string());
    let me = home.house.call("GET", "me", &used.cookie, Value::Null).await;
    assert_eq!(me.body["id"], id);
    assert_eq!(reads(&home.house, &bob).await, 401);
    assert!(!signs_in(&home.house, "bob", PASSWORD).await);
    let again = home
        .house
        .call("POST", "auth/enroll", "", with_code("bob", &code))
        .await;
    assert_eq!(again.status, 403);
    assert_eq!(audited(&home.house, "reader-account-reset"), 1);
}

#[tokio::test]
async fn a_code_used_where_the_reader_is_signed_in_keeps_that_device() {
    let home = Home::new().await;
    let bob = home.house.enroll("bob", PHONE).await;
    let tablet = home.house.sign_in("bob", From::App("tablet", "iPad"), "").await;
    let (_, code) = code_for(&home.house, "bob").await;
    let elsewhere = home
        .house
        .call("POST", "auth/enroll", &home.phone, with_code("bob", &code))
        .await;
    assert_eq!(elsewhere.status, 403);
    let used = home
        .house
        .call("POST", "auth/enroll", &bob, with_code("bob", &code))
        .await;
    assert_eq!(
        (used.status, used.cookie.as_str()),
        (200, bob.as_str()),
        "{}",
        used.body
    );
    assert_eq!(reads(&home.house, &bob).await, 200);
    assert_eq!(reads(&home.house, &tablet).await, 401);
}

#[tokio::test]
async fn a_code_never_opens_the_admins_own_account() {
    let home = Home::new().await;
    let (status, body) = code_for(&home.house, "ada").await;
    assert_eq!((status, body["code"].as_str()), (409, Some("admin_account_protected")));
}

#[tokio::test]
async fn a_new_password_ends_a_code_that_was_still_waiting() {
    let home = Home::new().await;
    let bob = home.house.enroll("bob", PHONE).await;
    let (_, code) = code_for(&home.house, "bob").await;
    assert_eq!(home.choose(&bob, by_password(PASSWORD)).await.0, 200);
    let used = home
        .house
        .call("POST", "auth/enroll", "", with_code("bob", &code))
        .await;
    assert_eq!(used.status, 403);
}

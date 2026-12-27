use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use crate::api::Api;
use crate::api::served::tests::{api, migrated};

pub(in crate::api) const ORIGIN: &str = "https://reader.example.test";
pub(in crate::api) const PASSWORD: &str = "A barge drifts along the canal";
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

pub(in crate::api) struct Reply {
    pub(in crate::api) status: u16,
    pub(in crate::api) body: Value,
    pub(in crate::api) cookie: String,
}

pub(in crate::api) struct House {
    pub(in crate::api) server: Arc<Api<crate::Tested>>,
    pub(in crate::api) db: Connection,
    pub(in crate::api) owner: String,
    state: tempfile::TempDir,
}

#[derive(Clone, Copy)]
pub(in crate::api) enum From<'a> {
    App(&'a str, &'a str),
    Browser(&'a str),
    OldApp,
    InSpanish,
}

impl House {
    pub(in crate::api) fn new() -> Self {
        Self::beside(&[])
    }

    pub(in crate::api) fn beside(folders: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for folder in folders {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        let db = migrated(dir.path());
        let token = "a".repeat(43);
        db.execute("INSERT INTO installation VALUES(1,'installation','owner')", [])
            .unwrap();
        db.execute(
            "INSERT INTO admin_session VALUES(?,?)",
            params![verifier(&token).as_slice(), now() + 3600],
        )
        .unwrap();
        let mut server = api(dir.path(), true, None);
        server.config.origins.push(ORIGIN.to_owned());
        Self {
            server: Arc::new(server),
            db,
            owner: format!("wordperch-owner={token}"),
            state: dir,
        }
    }

    pub(in crate::api) fn state(&self) -> &std::path::Path {
        self.state.path()
    }

    pub(in crate::api) async fn send(&self, sent: Request<Body>) -> Reply {
        let reply = Box::pin(self.server.serve(sent)).await.unwrap();
        let status = reply.status().as_u16();
        let cookie = reply.headers().get(header::SET_COOKIE).map_or_else(String::new, |v| {
            v.to_str().unwrap().split(';').next().unwrap().to_owned()
        });
        let bytes = to_bytes(reply.into_body(), 65_536).await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Reply { status, body, cookie }
    }

    pub(in crate::api) async fn call(&self, method: &str, path: &str, cookie: &str, body: Value) -> Reply {
        self.call_from(From::App("phone", "Test phone"), (method, path), cookie, body)
            .await
    }

    pub(in crate::api) async fn call_from(
        &self,
        from: From<'_>,
        (method, path): (&str, &str),
        cookie: &str,
        body: Value,
    ) -> Reply {
        let mut sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, cookie);
        sent = match from {
            From::App(kind, name) => sent
                .header("X-WordPerch-Device-Kind", kind)
                .header("X-WordPerch-Device-Name", name)
                .header(header::USER_AGENT, "Dart/3.12 (dart:io)"),
            From::Browser(agent) => sent
                .header("X-WordPerch-Device-Kind", "browser")
                .header(header::USER_AGENT, agent),
            From::OldApp => sent.header(header::USER_AGENT, "Dart/3.12 (dart:io)"),
            From::InSpanish => sent
                .header(header::ACCEPT_LANGUAGE, "es-MX, en;q=0.5")
                .header(header::USER_AGENT, "Dart/3.12 (dart:io)"),
        };
        self.send(sent.body(Body::from(body.to_string())).unwrap()).await
    }

    pub(in crate::api) async fn enroll(&self, name: &str, from: From<'_>) -> String {
        let invited = self
            .call(
                "POST",
                "admin/account-invitations",
                &self.owner,
                json!({ "username": name }),
            )
            .await;
        let enroll = json!({ "username": name, "password": PASSWORD, "invitation": invited.body["code"] });
        let reply = self.call_from(from, ("POST", "auth/enroll"), "", enroll).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.cookie
    }

    pub(in crate::api) async fn sign_in(&self, name: &str, from: From<'_>, earlier: &str) -> String {
        let login = json!({ "username": name, "password": PASSWORD });
        let reply = self.call_from(from, ("POST", "auth/wordperch"), earlier, login).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.cookie
    }

    pub(in crate::api) async fn devices(&self, cookie: &str) -> Vec<Value> {
        let reply = self.call("GET", "me/devices", cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body["devices"].as_array().unwrap().clone()
    }

    pub(in crate::api) async fn device_named(&self, cookie: &str, name: &str) -> String {
        self.devices(cookie)
            .await
            .iter()
            .find(|device| device["name"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    pub(in crate::api) fn count(&self, sql: &str) -> i64 {
        self.db.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    pub(in crate::api) async fn owner_key(&self) -> String {
        self.owner_key_from(&self.owner).await
    }

    pub(in crate::api) async fn owner_key_from(&self, owner: &str) -> String {
        let key = json!({ "label": "Script", "scopes": ["admin"] });
        let made = self.call("POST", "admin/keys", owner, key).await;
        format!("Bearer {}", made.body["secret"].as_str().unwrap())
    }

    pub(in crate::api) async fn with_key(&self, key: &str, method: &str, path: &str, cookie: &str) -> u16 {
        self.answered_with_key(key, method, path, cookie).await.status
    }

    pub(in crate::api) async fn answered_with_key(&self, key: &str, method: &str, path: &str, cookie: &str) -> Reply {
        let sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::AUTHORIZATION, key)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        self.send(sent).await
    }

    pub(in crate::api) async fn elsewhere(&self, method: &str, path: &str, cookie: &str) -> Reply {
        let sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, "https://other.example.test")
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        self.send(sent).await
    }

    pub(in crate::api) fn library(&self) {
        self.db
            .execute(
                "INSERT INTO library_connection(id,base_url) VALUES('native-folders','')",
                [],
            )
            .unwrap();
        self.db
            .execute(
                "INSERT INTO library_member(connection_id,key,name,provider,position,enabled,owner_link,added_at)
                 VALUES('native-folders','books','Books','folder',1,1,X'01',0)",
                [],
            )
            .unwrap();
    }

    pub(in crate::api) async fn inbox(&self, from: From<'_>, cookie: &str) -> Vec<Value> {
        let reply = self.call_from(from, ("GET", "me/inbox"), cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body["items"].as_array().unwrap().clone()
    }
}

const PHONE: From<'static> = From::App("phone", "Ada%E2%80%99s%20iPhone");
const TABLET: From<'static> = From::App("tablet", "iPad");

#[tokio::test]
async fn the_list_names_every_device_and_marks_this_one() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    house.sign_in("ada", From::Browser(SAFARI), "").await;
    let ada: String = house
        .db
        .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,?)",
            params![
                "00000000-0000-4000-8000-000000000001",
                ada,
                "Living room",
                verifier("tv").as_slice(),
                now() + 100,
                5
            ],
        )
        .unwrap();
    let devices = house.devices(&phone).await;
    let seen: Vec<_> = devices
        .iter()
        .map(|d| {
            (
                d["name"].as_str().unwrap(),
                d["kind"].as_str().unwrap(),
                d["current"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("Ada\u{2019}s iPhone", "phone", true),
            ("Safari on Mac", "browser", false),
            ("Living room", "tv", false)
        ]
    );
    assert!(devices.iter().all(|d| d["lastActiveAt"].is_i64()));
    let stored = house.count("SELECT count(*) FROM pragma_table_info('session_device') WHERE name LIKE '%address%' OR name LIKE '%ip%' OR name LIKE '%location%'");
    assert_eq!(stored, 0);
}

#[tokio::test]
async fn a_sign_in_made_before_names_is_unknown_until_it_is_next_used() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let old = house.sign_in("ada", From::OldApp, "").await;
    house
        .db
        .execute(
            "UPDATE session_device SET last_active_at=NULL,signed_in_at=NULL WHERE kind='unknown'",
            [],
        )
        .unwrap();
    let unknown = house.devices(&phone).await;
    let unknown = unknown.iter().find(|d| d["kind"] == "unknown").unwrap();
    assert!(unknown["name"].is_null() && unknown["lastActiveAt"].is_null());
    let state = house
        .call_from(
            From::App("tablet", "Old%20iPad"),
            ("GET", "auth/session"),
            &old,
            Value::Null,
        )
        .await;
    assert_eq!(state.body["state"], "signed_in");
    let named = house.device_named(&phone, "Old iPad").await;
    assert_eq!(named, unknown["id"].as_str().unwrap());
}

#[tokio::test]
async fn activity_is_saved_at_most_once_in_five_minutes() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    house.devices(&phone).await;
    house
        .db
        .execute("UPDATE session_device SET last_active_at=7", [])
        .unwrap();
    house.devices(&phone).await;
    assert_eq!(house.count("SELECT last_active_at FROM session_device"), 7);
    let seen = super::Seen::default();
    assert!(seen.due([1; 32], 1000));
    assert!(!seen.due([1; 32], 1299));
    assert!(seen.due([1; 32], 1300));
    for n in 0..10_000_u32 {
        let mut other = [0; 32];
        other[..4].copy_from_slice(&n.to_be_bytes());
        seen.due(other, 1300);
    }
    assert!(seen.0.lock().unwrap().len() <= super::REMEMBERED);
}

#[tokio::test]
async fn one_device_is_renamed_and_signed_out_and_learns_it_was_remote() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let tablet = house.sign_in("ada", TABLET, "").await;
    let bob = house.enroll("bob", From::App("phone", "Bob")).await;
    let id = house.device_named(&phone, "iPad").await;
    let path = format!("me/devices/{id}");
    let name = |name: &str| json!({ "name": name });
    assert_eq!(house.call("PUT", &path, &phone, name("Kitchen iPad")).await.status, 204);
    assert_eq!(house.call("PUT", &path, &phone, name(" ")).await.status, 422);
    assert_eq!(house.call("PUT", &path, &bob, name("Mine")).await.status, 404);
    assert_eq!(house.call("DELETE", &path, &bob, Value::Null).await.status, 404);
    assert_eq!(house.device_named(&phone, "Kitchen iPad").await, id);
    assert_eq!(house.call("DELETE", &path, &phone, Value::Null).await.status, 204);
    assert_eq!(house.call("GET", "me", &tablet, Value::Null).await.status, 401);
    let state = |cookie: String| async move { house.call("GET", "auth/session", &cookie, Value::Null).await.body };
    assert_eq!(state(tablet).await["state"], "signed_out_remotely");
}

#[tokio::test]
async fn signing_out_this_device_clears_its_cookie_and_is_not_remote() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let here = house.devices(&phone).await;
    let path = format!("me/devices/{}", here[0]["id"].as_str().unwrap());
    let reply = house.call("DELETE", &path, &phone, Value::Null).await;
    assert_eq!((reply.status, reply.cookie.as_str()), (204, "wordperch-reader="));
    let state = house.call("GET", "auth/session", &phone, Value::Null).await;
    assert_eq!(state.body["state"], "signed_out");
}

#[tokio::test]
async fn the_others_are_signed_out_together() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let tablet = house.sign_in("ada", TABLET, "").await;
    let bob = house.enroll("bob", From::App("phone", "Bob")).await;
    let end = |body: Value| house.call("POST", "me/devices/sign-out-others", &phone, body);
    assert_eq!(end(json!({})).await.body["code"], "account_password_needed");
    let wrong = json!({ "password": "not the password at all" });
    assert_eq!(end(wrong).await.body["code"], "admin_proof_rejected");
    assert_eq!(house.call("GET", "me", &tablet, Value::Null).await.status, 200);
    assert_eq!(end(json!({ "password": PASSWORD })).await.status, 204);
    assert_eq!(house.devices(&phone).await.len(), 1);
    assert_eq!(house.devices(&bob).await.len(), 1);
    assert_eq!(house.call("GET", "me", &tablet, Value::Null).await.status, 401);
}

#[tokio::test]
async fn the_other_devices_hear_of_a_new_sign_in_and_can_end_it() {
    let house = House::new();
    house.library();
    let phone = house.enroll("ada", PHONE).await;
    assert_eq!(house.count("SELECT count(*) FROM reader_inbox_item"), 0);
    let stranger = house.sign_in("ada", From::Browser(SAFARI), "").await;
    let items = house.inbox(PHONE, &phone).await;
    let notice = items.first().unwrap();
    assert_eq!(notice["kind"], "security");
    assert!(
        notice["body"]
            .as_str()
            .unwrap()
            .starts_with("Safari on Mac just signed in")
    );
    assert_eq!(
        house.inbox(From::OldApp, &phone).await[0]["kind"],
        "admin",
        "an app that predates security notices can still read them"
    );
    assert_eq!(house.inbox(From::Browser(SAFARI), &stranger).await, Vec::<Value>::new());
    let path = format!("me/devices/{}", notice["deviceId"].as_str().unwrap());
    assert_eq!(house.call("DELETE", &path, &phone, Value::Null).await.status, 204);
    assert_eq!(house.call("GET", "me", &stranger, Value::Null).await.status, 401);
    let after = house.inbox(PHONE, &phone).await;
    assert!(after[0]["deviceId"].is_null());
}

#[tokio::test]
async fn signing_in_again_in_the_same_browser_is_not_a_new_device() {
    let house = House::new();
    let first = house.enroll("ada", From::Browser(SAFARI)).await;
    let again = house.sign_in("ada", From::Browser(SAFARI), &first).await;
    assert_eq!(house.count("SELECT count(*) FROM reader_inbox_item"), 0);
    assert_eq!(house.devices(&again).await.len(), 1);
}

fn mark(cookie: &str) -> String {
    URL_SAFE_NO_PAD.encode(verifier(cookie.split_once('=').unwrap().1))
}

impl House {
    async fn returns(&self, name: &str, (kind, reported): (&str, &str), left: String) -> String {
        let login = json!({ "username": name, "password": PASSWORD });
        let sent = Request::post("/api/v2/auth/wordperch")
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header("X-WordPerch-Device-Kind", kind)
            .header("X-WordPerch-Device-Name", reported)
            .header("X-WordPerch-Left", left);
        let reply = self.send(sent.body(Body::from(login.to_string())).unwrap()).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.cookie
    }

    async fn renames(&self, from: &str, device: &str, name: &str) {
        let id = self.device_named(from, device).await;
        let reply = self
            .call("PUT", &format!("me/devices/{id}"), from, json!({ "name": name }))
            .await;
        assert!(reply.status < 300, "{}", reply.body);
    }

    async fn names(&self, cookie: &str) -> Vec<String> {
        let shown = |device: &Value| device["name"].as_str().unwrap().to_owned();
        let mut names: Vec<_> = self.devices(cookie).await.iter().map(shown).collect();
        names.sort();
        names
    }
}

#[tokio::test]
async fn a_phone_that_left_while_the_server_was_away_is_one_device_when_it_returns() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let bob = house.enroll("bob", PHONE).await;
    let tablet = house.sign_in("ada", From::App("tablet", "Ada tablet"), "").await;
    for left in [mark(&bob), mark(&ada), "not a mark".to_owned()] {
        house.returns("ada", ("phone", "Ada phone"), left).await;
    }
    let status = async |cookie: &str| house.call("GET", "me", cookie, Value::Null).await.status;
    assert_eq!((status(&ada).await, status(&bob).await), (401, 200));
    assert_eq!(
        house.devices(&tablet).await.len(),
        4,
        "the tablet and three new sign-ins"
    );
}

#[tokio::test]
async fn a_phone_that_returns_keeps_the_name_its_reader_gave_it() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let tablet = house.sign_in("ada", TABLET, "").await;
    house.renames(&phone, "Ada\u{2019}s iPhone", "Hall phone").await;

    let phone = house.returns("ada", ("phone", "iPhone"), mark(&phone)).await;
    assert_eq!(house.names(&tablet).await, ["Hall phone", "iPad"]);
    house.renames(&phone, "Hall phone", "Porch phone").await;
    let phone = house.returns("ada", ("phone", "iPhone"), mark(&phone)).await;
    assert_eq!(house.names(&tablet).await, ["Porch phone", "iPad"]);

    house.renames(&tablet, "Porch phone", "Renamed while away").await;
    house.returns("ada", ("phone", "iPhone"), mark(&phone)).await;
    assert_eq!(house.names(&tablet).await, ["Renamed while away", "iPad"]);
}

#[tokio::test]
async fn a_phone_nobody_named_returns_with_the_name_it_gives_itself() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let bob = house.enroll("bob", PHONE).await;
    house.renames(&bob, "Ada\u{2019}s iPhone", "Bob only").await;

    let phone = house.returns("ada", ("phone", "New name"), mark(&phone)).await;
    assert_eq!(house.names(&phone).await, ["New name"]);
    house.renames(&phone, "New name", "Hall phone").await;
    assert_eq!(house.names(&phone).await, ["Hall phone"]);

    house.returns("ada", ("phone", "Second phone"), mark(&bob)).await;
    assert_eq!(house.names(&phone).await, ["Hall phone", "Second phone"]);
    assert_eq!(house.names(&bob).await, ["Bob only"]);
}

#[tokio::test]
async fn a_test_notification_needs_a_device_that_has_them_on() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let id = house.device_named(&phone, "Ada\u{2019}s iPhone").await;
    let reply = house
        .call("POST", &format!("me/devices/{id}/test"), &phone, Value::Null)
        .await;
    assert_eq!(
        (reply.status, reply.body["code"].as_str()),
        (409, Some("device_notifications_off"))
    );
    let missing = house.call("POST", "me/devices/missing/test", &phone, Value::Null).await;
    assert_eq!(missing.status, 404);
}

#[tokio::test]
async fn devices_refuse_other_origins_keys_and_televisions() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let id = house.device_named(&phone, "Ada\u{2019}s iPhone").await;
    let one = format!("me/devices/{id}");
    let test = format!("{one}/test");
    let key = house.owner_key().await;
    for (method, path) in [
        ("PUT", one.as_str()),
        ("DELETE", one.as_str()),
        ("POST", test.as_str()),
        ("POST", "me/devices/sign-out-others"),
    ] {
        assert_eq!(house.elsewhere(method, path, &phone).await.status, 403);
        assert_eq!(house.with_key(&key, method, path, &phone).await, 403);
        let tv = phone.replace("wordperch-reader", "wordperch-display");
        assert_eq!(house.call(method, path, &tv, json!({ "name": "TV" })).await.status, 401);
    }
    assert_eq!(house.with_key(&key, "GET", "me/devices", &phone).await, 403);
    assert_eq!(house.call("GET", "me/devices", "", Value::Null).await.status, 401);
    assert_eq!(house.devices(&phone).await.len(), 1);
}

#[tokio::test]
async fn an_admin_sees_only_a_name_a_type_and_the_last_activity() {
    let house = House::new();
    let phone = house.enroll("ada", PHONE).await;
    let ada = house.call("GET", "me", &phone, Value::Null).await.body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("admin/readers/{ada}/devices");
    assert_eq!(house.call("GET", &path, &phone, Value::Null).await.status, 403);
    let key = house.owner_key().await;
    assert_eq!(house.with_key(&key, "GET", &path, "").await, 403);
    let shown = house.call("GET", &path, &house.owner, Value::Null).await;
    let device = shown.body["devices"][0].as_object().unwrap();
    let mut fields: Vec<_> = device.keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(fields, ["id", "kind", "lastActiveAt", "name"]);
    let one = format!("{path}/{}", device["id"].as_str().unwrap());
    assert_eq!(house.call("DELETE", &one, &phone, Value::Null).await.status, 403);
    assert_eq!(house.elsewhere("DELETE", &one, &house.owner).await.status, 403);
    let wrong = one.replace(&ada, "00000000-0000-4000-8000-000000000009");
    assert_eq!(
        house.call("DELETE", &wrong, &house.owner, Value::Null).await.status,
        404
    );
    assert_eq!(house.call("DELETE", &one, &house.owner, Value::Null).await.status, 204);
    let state = house.call("GET", "auth/session", &phone, Value::Null).await;
    assert_eq!(state.body["state"], "signed_out_remotely");
}

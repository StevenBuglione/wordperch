use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use crate::api::Api;
use crate::api::served::tests::{api, migrated};
use crate::api::signed_in::tests::{From, House};

const ORIGIN: &str = "https://reader.example.test";

struct Client {
    server: Arc<Api<crate::Tested>>,
    owner: String,
    _state: tempfile::TempDir,
}

impl Client {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = migrated(dir.path());
        let token = "a".repeat(43);
        db.execute("INSERT INTO installation VALUES(1,'installation','owner')", [])
            .unwrap();
        db.execute(
            "INSERT INTO admin_session VALUES(?,?)",
            rusqlite::params![verifier(&token).as_slice(), now() + 3600],
        )
        .unwrap();
        let mut server = api(dir.path(), true, None);
        server.config.origins.push(ORIGIN.to_owned());
        Self {
            server: Arc::new(server),
            owner: format!("wordperch-owner={token}"),
            _state: dir,
        }
    }

    async fn request(&self, path: &str, cookie: &str, body: Value, status: u16) -> (Value, String) {
        let verb = if matches!(
            path,
            "me" | "me/preferences"
                | "me/libraries"
                | "notebook"
                | "auth/methods"
                | "me/credentials"
                | "books"
                | "home"
                | "me/ai"
                | "me/shelves"
        ) {
            "GET"
        } else if path.starts_with("notes/") {
            "PATCH"
        } else {
            "POST"
        };
        let sent = Request::builder()
            .method(verb)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, cookie)
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = Box::pin(self.server.serve(sent)).await.unwrap();
        let received = reply.status();
        let cookie_header = reply
            .headers()
            .get(header::SET_COOKIE)
            .map_or_else(String::new, |v| v.to_str().unwrap().to_owned());
        let cache = reply.headers().get(header::CACHE_CONTROL).unwrap().to_str().unwrap();
        assert!(cache.contains("no-store"));
        let bytes = to_bytes(reply.into_body(), 16384).await.unwrap();
        let data = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        assert_eq!(received.as_u16(), status, "{path}: {data}");
        (data, cookie_header)
    }
}

#[tokio::test]
async fn no_library_is_needed_to_enroll_sign_in_recover_and_revoke() {
    let cx = Client::new();
    let (methods, _) = cx.request("auth/methods", "", Value::Null, 200).await;
    assert_eq!(methods["wordPerch"], true);
    let invite = json!({"username":"ada"});
    cx.request("admin/account-invitations", "", invite.clone(), 403).await;
    let (invitation, _) = cx.request("admin/account-invitations", &cx.owner, invite, 200).await;
    let password = "A barge drifts along the canal";
    let enroll = json!({"username":"ada","password":password,"invitation":invitation["code"]});
    let (enrolled, set) = cx.request("auth/enroll", "", enroll, 200).await;
    assert!(set.contains("HttpOnly") && set.contains("Secure") && set.contains("SameSite=Strict"));
    let cookie = set.split(';').next().unwrap();
    let (me, _) = cx.request("me", cookie, Value::Null, 200).await;
    assert_eq!(me["name"], "ada");
    assert_eq!(me["libraryAvailable"], false);
    let (vault, _) = cx.request("me/credentials", cookie, Value::Null, 200).await;
    assert!(
        vault["slots"]
            .as_array()
            .unwrap()
            .iter()
            .all(|slot| slot["provider"] != "kavita")
    );
    assert_eq!(me["role"], "reader");
    cx.request("me/preferences", cookie, Value::Null, 200).await;
    let (linked, _) = cx.request("me/libraries", cookie, Value::Null, 200).await;
    assert_eq!(linked["libraries"], json!([]));
    cx.request("me/libraries", "", Value::Null, 401).await;
    for path in ["books", "home", "me/ai", "me/shelves"] {
        let (told, _) = cx.request(path, cookie, Value::Null, 409).await;
        assert_eq!(told["code"], "no_library", "{path}");
        let (told, _) = cx.request(path, "", Value::Null, 401).await;
        assert_eq!(told["code"], "sign_in_required", "{path}");
    }
    let note = "9b0f3f0e-6a4e-4a5e-8d3c-2f1f6f0b7a11";
    let added = json!({"id":note,"href":"one","start":1,"end":2,"quote":"a","body":"b"});
    for (path, body) in [
        (format!("notes/{note}"), json!({"body":"Mine"})),
        ("books/b1/notes".to_owned(), added),
    ] {
        let (told, _) = cx.request(&path, cookie, body, 503).await;
        assert_eq!(told["code"], "reader_unavailable", "{path} waits on the phone");
    }
    let (notes, _) = cx.request("notebook", cookie, Value::Null, 200).await;
    assert_eq!(notes["notes"], json!([]));
    let login = json!({"username":"ada","password":password});
    let (other, second) = cx.request("auth/wordperch", "", login.clone(), 200).await;
    assert_eq!(other["id"], me["id"]);
    let second = second.split(';').next().unwrap();
    cx.request("auth/logout-all", cookie, Value::Null, 204).await;
    cx.request("me", second, Value::Null, 401).await;
    let (told, _) = cx.request("books", cookie, Value::Null, 401).await;
    assert_eq!(told["code"], "sign_in_required", "signed out");
    let new_password = "A river runs beneath the bridge";
    let reset = json!({"username":"ada","password":new_password,"recoveryCode":enrolled["recoveryCode"]});
    let (changed, header) = cx.request("auth/recover", "", reset.clone(), 200).await;
    assert_eq!(header, "");
    assert_ne!(changed["recoveryCode"], enrolled["recoveryCode"]);
    cx.request("auth/recover", "", reset, 401).await;
    cx.request("auth/wordperch", "", login, 401).await;
    let (fresh, _) = cx
        .request(
            "auth/wordperch",
            "",
            json!({"username":"ada","password":new_password}),
            200,
        )
        .await;
    assert_eq!(fresh["id"], me["id"]);
}

#[tokio::test]
async fn a_foreign_origin_cannot_spend_an_invitation_or_set_a_session() {
    const OF_A_READER: [&str; 4] = [
        "auth/passkeys/register",
        "auth/passkeys/save",
        "auth/passkeys/clear",
        "auth/logout-all",
    ];
    let house = House::new();
    let ada = house.enroll("ada", From::App("phone", "Phone")).await;
    for path in OF_A_READER {
        let reply = house.elsewhere("POST", path, &ada).await;
        assert_eq!(
            (reply.status, &reply.body["code"]),
            (403, &json!("untrusted_origin")),
            "{path}"
        );
    }
    assert_eq!(house.devices(&ada).await.len(), 1, "they are still signed in");
    let cx = Client::new();
    for path in [
        "auth/wordperch",
        "auth/passkeys/register",
        "auth/passkeys/save",
        "auth/passkeys/challenge",
        "auth/passkeys/authenticate",
        "auth/passkeys/clear",
        "auth/enroll",
        "auth/recover",
        "auth/logout-all",
        "admin/account-invitations",
    ] {
        let sent = Request::post(format!("/api/v2/{path}"))
            .header(header::ORIGIN, "https://other.example.test")
            .header(header::COOKIE, &cx.owner)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(cx.server.serve(sent)).await.unwrap();
        let for_a_reader = OF_A_READER.contains(&path);
        assert_eq!(reply.status().as_u16(), if for_a_reader { 401 } else { 403 }, "{path}");
        assert!(!reply.headers().contains_key(header::SET_COOKIE));
    }
}

#[tokio::test]
async fn a_reader_with_no_library_deletes_their_profile() {
    let house = House::new();
    let session = house.enroll("ada", From::App("phone", "Old%20phone")).await;
    assert_eq!(house.count("SELECT count(*) FROM library_active_source"), 0);
    let gone = house.call("DELETE", "me", &session, Value::Null).await;
    assert_eq!(gone.status, 204, "{}", gone.body);
    assert!(gone.cookie.starts_with("wordperch-reader="), "{}", gone.cookie);
    assert_eq!(house.count("SELECT count(*) FROM reader_session"), 0);
    let after = house.call("DELETE", "me", &session, Value::Null).await;
    assert_eq!(after.status, 401, "{}", after.body);
}

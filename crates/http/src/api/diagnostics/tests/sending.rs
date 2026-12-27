use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use serde_json::{Value, json};

use super::super::keep;
use super::{PHONE, crash};
use crate::api::signed_in::tests::House;

type Got = Arc<Mutex<Vec<(String, String, String)>>>;

const COLLECTOR: &str = "admin/diagnostics/collector";

async fn heard(State(got): State<Got>, uri: Uri, headers: HeaderMap, body: String) -> StatusCode {
    let key = headers
        .get("authorization")
        .map_or("", |value| value.to_str().unwrap())
        .to_owned();
    got.lock().unwrap().push((uri.path().to_owned(), key, body));
    StatusCode::OK
}

async fn listening(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

async fn rest(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

#[tokio::test]
async fn nothing_is_sent_until_the_owner_enters_a_collector_and_nothing_after_it_is_removed() {
    let house = House::new();
    let got = Got::default();
    let address = listening(axum::Router::new().fallback(heard).with_state(Arc::clone(&got))).await;
    keep::spawn_sender(&house.server);
    let ada = house.enroll("ada", PHONE).await;
    house.develop(&ada).await;
    let search = json!({ "kind": "action", "at": wordperch_signals::record::now(), "action": "searched",
        "text": "lighthouse keepers" });
    let entries = json!([crash(), search]);
    assert_eq!(house.report(&ada, "before-0001", &entries).await.status, 200);
    house.seen("GET", "me/devices", &ada, true, &Value::Null).await;
    house.kept().await;
    rest(100).await;
    assert!(got.lock().unwrap().is_empty(), "off by default");
    assert_eq!(house.server_page().await["collector"], Value::Null);

    let input = json!({ "address": address, "key": "collector-key-1" });
    let reader = house.call("PUT", COLLECTOR, &ada, input.clone()).await;
    assert!(matches!(reader.status, 401 | 403), "a reader can't set it");
    let set = house.call("PUT", COLLECTOR, &house.owner, input).await;
    assert_eq!(set.status, 200, "{}", set.body);
    assert_eq!(set.body["collector"]["hasKey"], true);
    assert!(!set.body.to_string().contains("collector-key-1"));
    assert_eq!(house.report(&ada, "after-00001", &entries).await.status, 200);
    house
        .seen("GET", "me/devices?q=lighthouse", &ada, true, &Value::Null)
        .await;
    house.kept().await;
    let heard_at = |path: &str| got.lock().unwrap().iter().any(|(at, ..)| at == path);
    for path in ["/v1/traces", "/v1/logs", "/v1/metrics"] {
        let mut tries = 0;
        while !heard_at(path) && tries < 300 {
            tries += 1;
            rest(10).await;
        }
        assert!(heard_at(path), "{path}");
    }
    for (path, key, body) in got.lock().unwrap().iter() {
        assert_eq!(key, "Bearer collector-key-1", "{path}");
        assert!(serde_json::from_str::<Value>(body).is_ok());
        assert!(!body.contains("lighthouse") && !body.contains("Ada"), "{path}: {body}");
    }
    database_work_is_part_of_its_request(&got);
    let stored: Vec<u8> = house
        .db
        .query_row("SELECT sealed_key FROM telemetry_collector", [], |row| row.get(0))
        .unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains("collector-key-1"));
    rest(50).await;
    assert!(house.server_page().await["collector"]["sentAt"].is_i64());

    let removed = house.call("DELETE", COLLECTOR, &house.owner, Value::Null).await;
    assert_eq!((removed.status, &removed.body["collector"]), (200, &Value::Null));
    rest(100).await;
    got.lock().unwrap().clear();
    house.seen("GET", "me/devices", &ada, true, &Value::Null).await;
    house.kept().await;
    rest(100).await;
    assert!(got.lock().unwrap().is_empty());
}

fn database_work_is_part_of_its_request(got: &Got) {
    let spans: Vec<Value> = got
        .lock()
        .unwrap()
        .iter()
        .filter(|(path, ..)| path == "/v1/traces")
        .filter_map(|(.., body)| serde_json::from_str::<Value>(body).ok())
        .flat_map(|body| {
            let spans = &body["resourceSpans"][0]["scopeSpans"][0]["spans"];
            spans.as_array().unwrap().clone()
        })
        .collect();
    let of = |name: &str| spans.iter().filter(|span| span["name"] == name).collect::<Vec<_>>();
    let requests = of("request");
    let work = of("database");
    let inside = work.iter().filter(|work| {
        requests
            .iter()
            .any(|asked| asked["spanId"] == work["parentSpanId"] && asked["traceId"] == work["traceId"])
    });
    assert!(inside.count() > 0, "{spans:?}");
    let told = work[0]["attributes"].to_string();
    assert!(
        told.contains("sqlite") && told.contains("wordperch.database.statements"),
        "{told}"
    );
}

#[tokio::test]
async fn a_collector_that_refuses_is_told_in_plain_words() {
    let house = House::new();
    for (address, code) in [
        ("ftp://collector.test", "invalid_collector"),
        ("not an address", "invalid_collector"),
        ("http://8.8.8.8:4318", "collector_needs_https"),
        ("http://collector.invalid", "collector_not_found"),
    ] {
        let refused = house
            .call("PUT", COLLECTOR, &house.owner, json!({ "address": address }))
            .await;
        assert_eq!(
            (refused.status, &refused.body["code"]),
            (400, &json!(code)),
            "{address}"
        );
    }
    let address = listening(axum::Router::new().fallback(|| async { StatusCode::UNAUTHORIZED })).await;
    keep::spawn_sender(&house.server);
    let set = house
        .call("PUT", COLLECTOR, &house.owner, json!({ "address": address }))
        .await;
    assert_eq!(set.status, 200, "{}", set.body);
    house.kept().await;
    for _ in 0..300 {
        let page = house.server_page().await;
        if page["collector"]["problem"].is_string() {
            assert_eq!(page["collector"]["problem"], "The collector refused the key.");
            return;
        }
        rest(10).await;
    }
    panic!("the problem never showed");
}

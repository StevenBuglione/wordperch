use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_signals::{hub, record};

use super::keep;
use super::watch::watched;
use crate::api::signed_in::tests::{From, House, PASSWORD, Reply};

mod answers;
mod outsiders;
mod planted;
mod question;
mod sending;

const PHONE: From<'static> = From::App("phone", "Ada's phone");
const TRACE: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const REPORTS: &str = "me/diagnostics/reports";
const SPAN: &str = "00f067aa0ba902b7";

fn batch(id: &str, entries: &Value) -> Value {
    json!({
        "batch": id,
        "app": { "platform": "ios", "version": "0.9.0", "system": "26.2", "model": "iPhone17,1" },
        "entries": entries,
    })
}

fn crash() -> Value {
    json!({
        "kind": "crash", "at": record::now(), "trace": TRACE, "screen": "reader", "errorType": "SIGSEGV",
        "stack": ["#0      ReaderPage.build (package:wordperch/reader/page.dart:42:7)"],
    })
}

fn unpacked(bytes: &[u8]) -> String {
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes).read_to_string(&mut text).unwrap();
    text
}

fn on_disk(state: &Path) -> String {
    let files = ["telemetry.sqlite3", "telemetry.sqlite3-wal"];
    files
        .iter()
        .filter_map(|name| std::fs::read(state.join(name)).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

pub(in crate::api) async fn everything_kept(
    api: &Arc<crate::api::Api<crate::Tested>>,
    reader: &str,
) -> (String, String) {
    keep::collect(api, true).await.unwrap();
    let file = super::packed(&*api.records().unwrap(), Some(reader), None).unwrap();
    (unpacked(&file), on_disk(&api.config.state))
}

impl House {
    async fn kept(&self) {
        keep::collect(&self.server, true).await.unwrap();
    }

    async fn seen(&self, method: &str, path: &str, cookie: &str, traced: bool, body: &Value) -> Reply {
        let mut sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, "https://reader.example.test")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, cookie);
        if traced {
            sent = sent.header("traceparent", format!("00-{TRACE}-{SPAN}-01"));
        }
        let sent = sent.body(Body::from(body.to_string())).unwrap();
        let reply = Box::pin(watched(&self.server, sent, |request| async {
            Box::pin(self.server.serve(request)).await.unwrap()
        }))
        .await;
        let status = reply.status().as_u16();
        let bytes = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
        Reply {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            cookie: String::new(),
        }
    }

    async fn report(&self, cookie: &str, id: &str, entries: &Value) -> Reply {
        self.call_from(PHONE, ("POST", REPORTS), cookie, batch(id, entries))
            .await
    }

    async fn server_page(&self) -> Value {
        let page = self.call("GET", "admin/diagnostics", &self.owner, Value::Null).await;
        assert_eq!(page.status, 200, "{}", page.body);
        page.body
    }

    async fn problem(&self, listed: &Value) -> Value {
        let path = format!("admin/diagnostics/problems/{}", listed["id"]);
        let page = self.call("GET", &path, &self.owner, Value::Null).await;
        assert_eq!(page.status, 200, "{}", page.body);
        page.body
    }

    async fn file(&self, path: &str, cookie: &str) -> String {
        let sent = Request::builder()
            .uri(format!("/api/v2/{path}"))
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.server.serve(sent)).await.unwrap();
        assert_eq!(reply.status(), 200);
        let bytes = to_bytes(reply.into_body(), 1 << 24).await.unwrap();
        unpacked(&bytes)
    }

    async fn develop(&self, cookie: &str) {
        let on = self
            .call("PUT", "me/diagnostics/development", cookie, Value::Null)
            .await;
        assert_eq!(on.status, 200, "{}", on.body);
        assert_eq!(on.body["development"]["on"], true);
        assert!(on.body["development"]["until"].as_i64().unwrap() > record::now());
    }

    async fn mine(&self, cookie: &str) -> Value {
        self.kept().await;
        self.call("GET", "me/diagnostics", cookie, Value::Null).await.body
    }
}

#[tokio::test]
async fn an_error_a_slow_frame_and_a_failed_request_show_on_the_devices_own_server() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let yesterday = record::now() - 86_400_000;
    let entries = json!([
        { "kind": "error", "at": yesterday, "errorType": "StateError", "screen": "library",
          "stack": ["#0      Shelf.build (package:wordperch/library/shelf.dart:9:3)"] },
        { "kind": "frames", "at": yesterday, "screen": "reader", "shown": 600, "slow": 40, "frozen": 2, "longestMs": 910 },
        { "kind": "request", "at": yesterday, "route": "/api/v2/me/diagnostics", "durationMs": 8000 },
    ]);
    let first = house.report(&ada, "offline-batch-1", &entries).await;
    assert_eq!((first.status, &first.body["recorded"]), (200, &json!(true)));
    let again = house.report(&ada, "offline-batch-1", &entries).await;
    assert_eq!((again.status, &again.body["recorded"]), (200, &json!(true)));
    let page = house.server_page().await;
    let problems = page["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 3, "{page}");
    for problem in problems {
        assert_eq!(problem["device"], "Ada's phone");
        assert_eq!(problem["reader"], "ada");
        assert_eq!(problem["count"], 1, "a batch sent again counts once");
        assert_eq!(problem["last"], yesterday);
    }
}

#[tokio::test]
async fn slow_frames_of_a_page_turn_count_once_under_reader() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let at = record::now();
    let frames = |screen: &str, shown: u32, frozen: u32| {
        json!({ "kind": "frames", "at": at, "screen": screen, "shown": shown, "slow": 12, "frozen": frozen,
                "longestMs": 720 })
    };
    let turns = ["page_slide", "page_curl", "page_fade", "page_scroll"];
    let same = json!([frames("reader", 600, 1), frames("page_curl", 90, 1)]);
    assert_eq!(house.report(&ada, "one-page-turn-1", &same).await.status, 200);
    let page = house.server_page().await;
    assert_eq!(page["problems"].as_array().unwrap().len(), 1, "{page}");
    assert_eq!(page["problems"][0]["text"], "Scrolling wasn’t smooth");
    assert_eq!(page["problems"][0]["count"], 1, "{page}");

    let parts: Vec<_> = turns
        .iter()
        .flat_map(|turn| [0, 1].map(|frozen| frames(turn, 90, frozen)))
        .collect();
    assert_eq!(house.report(&ada, "every-page-turn", &json!(parts)).await.status, 200);
    let page = house.server_page().await;
    assert_eq!(page["problems"].as_array().unwrap().len(), 1, "{page}");
    assert_eq!(page["problems"][0]["count"], 1, "{page}");

    let focus = json!([frames("focus", 300, 1)]);
    assert_eq!(house.report(&ada, "focus-on-its-own", &focus).await.status, 200);
    let page = house.server_page().await;
    assert_eq!(page["problems"][0]["count"], 2, "Focus is a screen of its own: {page}");

    let crash = json!([{ "kind": "crash", "at": at, "screen": "page_curl", "errorType": "SIGSEGV" }]);
    assert_eq!(house.report(&ada, "crash-in-a-turn", &crash).await.status, 200);
    let page = house.server_page().await;
    assert_eq!(
        page["problems"].as_array().unwrap().len(),
        2,
        "a crash is never left out: {page}"
    );

    let (file, _) = everything_kept(&house.server, "ada").await;
    for turn in turns {
        assert!(file.contains(turn), "{turn} is still in the records");
    }
}

#[tokio::test]
async fn a_problem_opens_with_what_someone_fixing_it_needs() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let bo = house.enroll("bob", From::App("tablet", "Bob's tablet")).await;
    let at = record::now();
    let entries = json!([
        { "kind": "start", "at": at - 9_000, "durationMs": 700 },
        { "kind": "book_open", "at": at - 5_000, "screen": "reader", "durationMs": 900 },
        { "kind": "crash", "at": at, "screen": "reader", "errorType": "SIGSEGV",
          "stack": ["#0      ReaderPage.build (package:wordperch/reader/page.dart:42:7)"] },
    ]);
    assert_eq!(house.report(&bo, "bobs-own-0001", &entries).await.status, 200);
    assert_eq!(house.report(&ada, "adas-own-0001", &entries).await.status, 200);
    let page = house.server_page().await;
    let listed = page["problems"].as_array().unwrap();
    let listed = listed.iter().find(|problem| problem["reader"] == "ada").unwrap();
    assert_eq!(listed["text"], "The app closed unexpectedly");
    let shown = house.problem(listed).await;
    assert_eq!(&shown["problem"], listed);
    assert_eq!(
        shown["codes"],
        json!([{ "code": "device_crash · SIGSEGV", "count": 1 }])
    );
    assert_eq!(
        shown["places"],
        json!(["ReaderPage.build package:wordperch/reader/page.dart:42:7"])
    );
    assert_eq!(shown["appVersion"], "0.9.0");
    assert_eq!(
        (&shown["system"], &shown["model"]),
        (&json!("iOS 26.2"), &json!("iPhone17,1"))
    );
    assert_ne!(shown["serverVersion"].as_str().unwrap(), "");
    let before: Vec<_> = shown["before"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| &step["text"])
        .collect();
    assert_eq!(
        before,
        ["The app started", "A book was opened"],
        "only this device's own steps"
    );
    let path = format!("admin/diagnostics/problems/{}", listed["id"]);
    let refused = house.call("GET", &path, &ada, Value::Null).await;
    assert!(matches!(refused.status, 401 | 403), "{}", refused.status);
    let missing = house
        .call("GET", "admin/diagnostics/problems/0", &house.owner, Value::Null)
        .await;
    assert_eq!(
        (missing.status, &missing.body["code"]),
        (404, &json!("problem_not_found"))
    );
}

#[tokio::test]
async fn only_a_signed_in_device_reports_and_only_as_itself() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let bo = house.enroll("bob", From::App("tablet", "Bob's tablet")).await;
    let entries = json!([crash()]);
    let body = batch("signed-out-1", &entries);
    assert_eq!(house.call("POST", REPORTS, "", body.clone()).await.status, 401);
    let stranger = format!("wordperch-reader={}", "x".repeat(43));
    assert_eq!(house.call("POST", REPORTS, &stranger, body).await.status, 401);
    assert_eq!(house.elsewhere("POST", REPORTS, &ada).await.status, 403);
    let key = house.owner_key().await;
    assert_eq!(house.with_key(&key, "POST", REPORTS, "").await, 403);
    for (method, path) in [
        ("GET", "me/diagnostics"),
        ("GET", "me/diagnostics/file"),
        ("GET", "admin/diagnostics"),
        ("GET", "admin/diagnostics/file"),
        ("DELETE", "admin/diagnostics"),
    ] {
        assert_eq!(house.with_key(&key, method, path, "").await, 403, "{path}");
    }
    for path in ["admin/diagnostics", "admin/diagnostics/file"] {
        let refused = house.call("GET", path, &bo, Value::Null).await;
        assert!(matches!(refused.status, 401 | 403), "{path}: {}", refused.status);
    }
    let mut claimed = batch("claims-ada-1", &entries);
    claimed["reader"] = json!("ada");
    assert_eq!(house.call("POST", REPORTS, &bo, claimed).await.status, 400);
    assert_eq!(house.report(&bo, "from-bo-0001", &entries).await.status, 200);
    let page = house.server_page().await;
    assert_eq!(page["problems"][0]["reader"], "bob");
    assert_eq!(page["problems"].as_array().unwrap().len(), 1);

    let phone = house.device_named(&ada, "Ada's phone").await;
    let other = house.sign_in("ada", From::App("tablet", "Ada's tablet"), "").await;
    let revoked = house
        .call("DELETE", &format!("me/devices/{phone}"), &other, Value::Null)
        .await;
    assert_eq!(revoked.status, 204, "{}", revoked.body);
    assert_eq!(house.report(&ada, "revoked-0001", &entries).await.status, 401);
}

#[tokio::test]
async fn a_broken_or_greedy_device_is_stopped() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let now = record::now();
    for (n, entry) in [
        json!({ "kind": "error", "at": now }),
        json!({ "kind": "explosion", "at": now }),
        json!({ "kind": "crash", "at": -1, "errorType": "SIGSEGV" }),
        json!({ "kind": "crash", "at": now, "errorType": "SIGSEGV", "trace": "not a trace" }),
        json!({ "kind": "crash", "at": now, "errorType": "SIGSEGV", "note": "a field nobody declared" }),
    ]
    .into_iter()
    .enumerate()
    {
        let entries = json!([crash(), entry]);
        let reply = house.report(&ada, &format!("broken-{n:05}"), &entries).await;
        assert_eq!(reply.status, 400, "{entries}");
    }
    assert_eq!(
        house.mine(&ada).await["everydayRecords"],
        0,
        "one wrong field refuses the whole batch"
    );
    let sixth = house.report(&ada, "sixth-00001", &json!([crash()])).await;
    assert_eq!(sixth.status, 200, "{}", sixth.body);
    assert_eq!(house.report(&ada, "seventh-001", &json!([])).await.status, 429);

    let bo = house.enroll("bob", PHONE).await;
    let many = json!(vec![crash(); 201]);
    assert_eq!(house.report(&bo, "too-many-01", &many).await.status, 400);
    let large = json!([{ "kind": "action", "at": now, "action": "tapped", "text": "x".repeat(300_000) }]);
    assert!(matches!(
        house.report(&bo, "too-large-1", &large).await.status,
        400 | 413
    ));
    assert_eq!(house.report(&bo, "short", &json!([])).await.status, 400);
}

#[tokio::test]
async fn a_nearly_full_disk_tells_the_device_to_drop_its_batch() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    house.develop(&ada).await;
    let records = house.server.records().unwrap();
    wordperch_telemetry_api::Records::collect(
        &*records,
        record::now(),
        wordperch_telemetry_api::Gauges {
            free: Some(1),
            queued: None,
        },
    )
    .unwrap();
    let reply = house.report(&ada, "disk-full-01", &json!([crash()])).await;
    assert_eq!((reply.status, &reply.body["recorded"]), (200, &json!(false)));
}

#[tokio::test]
async fn development_mode_covers_one_account_says_so_and_can_be_deleted() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    let tablet = house.sign_in("ada", From::App("tablet", "Ada's tablet"), "").await;
    let bo = house.enroll("bob", PHONE).await;
    assert_eq!(house.mine(&ada).await["development"]["on"], false);
    house.develop(&ada).await;
    assert_eq!(
        house.mine(&tablet).await["development"]["on"],
        true,
        "every device of hers shows it"
    );
    assert_eq!(house.mine(&bo).await["development"]["on"], false);
    assert_eq!(house.server_page().await["developmentReaders"], json!(["ada"]));

    let entry = |words: &str| json!([{ "kind": "action", "at": record::now(), "action": "searched", "screen": "search", "text": words }]);
    let told = house.report(&ada, "ada-search-1", &entry("lighthouse keepers")).await;
    assert_eq!(told.body["development"], true);
    let told = house.report(&bo, "bo-search-01", &entry("secret gardens")).await;
    assert_eq!(told.body["development"], false);
    house
        .seen("GET", "me/devices?q=tall+ships", &ada, true, &Value::Null)
        .await;
    house
        .seen("GET", "me/devices?q=hidden+harbours", &bo, true, &Value::Null)
        .await;

    let hers = house.mine(&ada).await;
    assert_eq!(hers["developmentRecords"], 2, "{hers}");
    assert_eq!(house.mine(&bo).await["developmentRecords"], 0);
    let file = house.file("me/diagnostics/file", &ada).await;
    assert!(
        file.contains("lighthouse keepers") && file.contains("tall ships"),
        "{file}"
    );
    assert!(!file.contains("secret gardens") && !file.contains("hidden harbours"));
    let bos = house.file("me/diagnostics/file", &bo).await;
    assert!(!bos.contains("lighthouse") && !bos.contains("tall ships"));
    let shared = house.file("admin/diagnostics/file", &house.owner).await;
    assert!(!shared.contains("lighthouse") && !shared.contains("tall ships"));

    let off = house
        .call("DELETE", "me/diagnostics/development?delete=true", &ada, Value::Null)
        .await;
    assert_eq!((off.status, &off.body["development"]["on"]), (200, &json!(false)));
    assert_eq!(off.body["developmentRecords"], 0);
    assert!(!house.file("me/diagnostics/file", &ada).await.contains("lighthouse"));
    assert!(hub::development("ada").is_none());
}

#[tokio::test]
async fn a_server_started_in_development_mode_keeps_it_on_for_its_owner() {
    let mut house = House::new();
    Arc::get_mut(&mut house.server).unwrap().config.development_mode = true;
    let ada = house.enroll("ada", PHONE).await;
    house
        .db
        .execute(
            "INSERT INTO admin_account(principal_id,linked_at) SELECT principal_id,1 FROM reader_account",
            [],
        )
        .unwrap();
    keep::refresh(&house.server).await.unwrap();
    let mine = house.mine(&ada).await;
    assert_eq!(mine["development"], json!({ "on": true, "until": null, "fixed": true }));
    let off = house
        .call("DELETE", "me/diagnostics/development", &ada, Value::Null)
        .await;
    assert_eq!((off.status, &off.body["code"]), (409, &json!("development_mode_fixed")));
}

#[tokio::test]
async fn the_owner_deletes_everything_and_a_deleted_account_takes_its_records_along() {
    let house = House::new();
    house.library();
    let ada = house.enroll("ada", PHONE).await;
    let bo = house.enroll("bob", PHONE).await;
    house.develop(&ada).await;
    let entries = json!([crash(), { "kind": "action", "at": record::now(), "action": "tapped", "target": "openBook" }]);
    assert_eq!(house.report(&ada, "ada-batch-01", &entries).await.status, 200);
    assert_eq!(house.report(&bo, "bo-batch-001", &entries).await.status, 200);
    assert_eq!(house.server_page().await["records"], 3);

    let reply = house.call("DELETE", "me", &ada, Value::Null).await;
    assert_eq!(reply.status, 204, "{}", reply.body);
    let page = house.server_page().await;
    assert_eq!(page["records"], 1, "{page}");
    assert_eq!(page["problems"][0]["reader"], "bob");
    assert_eq!(page["developmentReaders"], json!([]));

    let gone = house
        .call("DELETE", "admin/diagnostics", &house.owner, Value::Null)
        .await;
    assert_eq!(gone.status, 204, "{}", gone.body);
    assert_eq!(house.server_page().await["records"], 0);
}

#[tokio::test]
async fn a_slow_or_failed_request_is_kept_under_the_apps_trace() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    house.develop(&ada).await;
    let reply = house.seen("GET", "me/devices", &ada, true, &Value::Null).await;
    assert_eq!(reply.status, 200);
    house.kept().await;
    let file = house.file("me/diagnostics/file", &ada).await;
    let line = file
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|line| line["event"] == "request")
        .unwrap();
    assert_eq!(
        (&line["trace_id"], &line["parent_span_id"]),
        (&json!(TRACE), &json!(SPAN)),
        "{line}"
    );
    assert_eq!(line["attributes"]["http.route"], "/api/v2/me/devices");
    assert!(
        line["attributes"]["wordperch.database.statements"].as_i64().unwrap() > 0,
        "{line}"
    );
}

#[test]
fn no_ai_tool_offers_what_was_recorded() {
    use wordperch_mcp_api::tools::{Offers, Tools};
    let every = Offers {
        nothing: false,
        book: true,
        acts: true,
        chats: true,
        passage: true,
        project: false,
        pages: true,
        helpers: true,
    };
    let names = <crate::Tested as crate::Services>::McpTools::turn_names(every);
    assert!(names.len() > 5);
    for name in names {
        assert!(!name.contains("diagnostic") && !name.contains("telemetry"), "{name}");
    }
}

#[tokio::test]
async fn a_paired_tv_reports_as_its_reader() {
    let house = House::new();
    house.library();
    house.enroll("ada", PHONE).await;
    let token = "T".repeat(43);
    house
        .db
        .execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             SELECT '00000000-0000-4000-8000-000000000001', principal_id, 'Living room', ?1, ?2, 5 FROM reader_account",
            rusqlite::params![
                wordperch_crypto::tokens::verifier(&token).as_slice(),
                wordperch_store::now() + 1_000
            ],
        )
        .unwrap();
    let sent = batch("from-the-tv-1", &json!([crash()]));
    let path = format!("display/{REPORTS}");
    let tv = format!("wordperch-display={token}");
    let reply = house.call("POST", &path, &tv, sent.clone()).await;
    assert_eq!(
        (reply.status, &reply.body["recorded"]),
        (200, &json!(true)),
        "{}",
        reply.body
    );
    let page = house.server_page().await;
    assert_eq!(page["problems"][0]["device"], "Living room", "{page}");
    assert_eq!(page["problems"][0]["reader"], "ada");
    house.db.execute("DELETE FROM display_device", []).unwrap();
    assert_eq!(house.call("POST", &path, &tv, sent).await.status, 401);
}

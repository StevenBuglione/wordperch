use std::collections::HashSet;
use std::sync::Arc;

use serde_json::json;

use super::*;

const TOKEN: &str = "Xy3_-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKL";

fn ids() -> Ids {
    Ids::new(Arc::new(HashSet::new()))
}

fn norm(value: &Value) -> Value {
    normalize(value, None, &mut ids())
}

#[test]
fn a_writers_cover_is_one_of_their_books() {
    let found = json!({"books": [{"id": "b"}], "authors": [{"id": 1, "cover": "x"}], "xml": ["<link rel=\"http://opds-spec.org/image\" href=\"/opds/books/x/cover\"/>"]});
    let masked = chosen_by_id("/api/v2/search?query=a", &found);
    assert_eq!(masked["authors"][0]["cover"], "<one of their books>");
    assert_eq!((&masked["books"], &masked["xml"]), (&found["books"], &found["xml"]));
    let listed = chosen_by_id("/opds/authors", &found);
    assert!(
        listed["xml"][0]
            .as_str()
            .is_some_and(|l| l.contains("<one of their books>"))
    );
    assert_eq!(*chosen_by_id("/api/v2/books", &found), found);
}

#[test]
fn a_screens_answers_differ_only_in_the_servers_start() {
    let told = |start: &str, count: &str| json!({"server": start, "version": format!("{start}-{count}")});
    let shown = |body: &Value| chosen_by_id("/api/v2/display/commands?wait=1", body).into_owned();
    assert_eq!(shown(&told("f4ca4942", "5-1")), shown(&told("316c1cb9", "5-1")));
    assert_ne!(shown(&told("f4ca4942", "5-1")), shown(&told("316c1cb9", "6-1")));
    let news = |start: &str, count: &str| json!({"changed": format!("{start}-{count}")});
    assert_eq!(shown(&news("aa11938c", "2-1")), shown(&news("577be2e0", "2-1")));
    assert_ne!(shown(&news("aa11938c", "2-1")), shown(&news("577be2e0", "3-1")));
}

#[test]
fn json_in_mcp_text_is_masked() {
    let reply = |at: &str| {
        let inner = json!({"id": "7d1f0c2a-4b8e-4c1d-9a3e-5f6b7c8d9e01", "updatedAt": at, "text": "a note"});
        json!({"result": {"content": [{"type": "text", "text": inner.to_string()}]}})
    };
    let first = normalize(&reply("2026-12-17T22:00:00.999Z"), None, &mut ids());
    let second = normalize(&reply("2026-12-17T22:00:01.001Z"), None, &mut ids());
    assert_eq!(first, second);
    let text = first["result"]["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("<time>") && text.contains("a note"), "{text}");
    let plain = json!({"text": "[not json"});
    assert_eq!(normalize(&plain, None, &mut ids())["text"], "[not json");
}

#[test]
fn the_overviews_uptime_and_load_are_masked() {
    let overview = json!({"version": "0.1.0", "uptimeSeconds": 12, "readers": 2,
        "health": {"cpuPercent": null, "memoryPercent": 41, "diskTotalBytes": 9}});
    assert_eq!(
        norm(&overview),
        json!({"version": "0.1.0", "uptimeSeconds": "<measure>", "readers": 2,
            "health": {"cpuPercent": "<measure>", "memoryPercent": "<measure>", "diskTotalBytes": "<measure>"}})
    );
    assert_eq!(norm(&json!({"health": 3})), json!({"health": 3}), "only the overview's");
}

#[test]
fn tokens_inside_text_are_masked() {
    let mut ids = ids();
    assert_eq!(
        normalize_text(
            "api/v2/highlights/export?ticket=gH6C6JVj4m9RU4RTUATII2DV7WZi8_ZMyDrSbeiE2eA",
            &mut ids
        ),
        "api/v2/highlights/export?ticket=<token>"
    );
    assert_eq!(
        normalize_text("invalid_highlight_query", &mut ids),
        "invalid_highlight_query"
    );
}

#[test]
fn shelf_and_font_ids_are_identifiers() {
    let mut ids = ids();
    assert_eq!(
        normalize_text("/api/v2/me/shelves/shelf-Ab_9-xYzAb_9-xYz/books", &mut ids),
        "/api/v2/me/shelves/<id1>/books"
    );
    assert_eq!(normalize_text("font-0123456789abcdef", &mut ids), "<id2>");
    assert_eq!(
        normalize_text("kept-47d3e2e0-6515-4fc4-8434-397500031ae5", &mut ids),
        "kept-<id3>"
    );
    assert_eq!(
        normalize_text("/api/v2/admin/home/dates/date-0a1b2c3d", &mut ids),
        "/api/v2/admin/home/dates/<id4>"
    );
    assert_eq!(normalize_text("date-0A1B2C3D", &mut ids), "date-0A1B2C3D");
    assert_eq!(
        normalize_text("shelf-not_found/invalid_shelf", &mut ids),
        "shelf-not_found/invalid_shelf"
    );
    assert_eq!(
        norm(&json!({"principal_id": "r", "name": "inbox.seenAt", "value": "1800000000"})),
        json!({"principal_id": "r", "name": "inbox.seenAt", "value": "<time>"})
    );
    assert_eq!(
        norm(&json!({"principal_id": "r", "name": "inbox.seenAt:phone", "value": "1800000000"})),
        json!({"principal_id": "r", "name": "inbox.seenAt:phone", "value": "<time>"})
    );
    for (seen, kept) in [
        ("127.0.0.1:36035", "127.0.0.1:<test port>"),
        ("speech.example.org:36035", "speech.example.org:36035"),
    ] {
        for key in ["destination", "label", "model", "name"] {
            assert_eq!(norm(&json!({key: seen})), json!({key: kept}));
        }
    }
    assert_eq!(
        norm(&json!({"name": "ask.keepDays", "value": "90"})),
        json!({"name": "ask.keepDays", "value": "90"})
    );
}

#[test]
fn how_full_the_test_machines_disk_is_does_not_count() {
    let alert = |kind: &str, name: &str| norm(&json!({"kind": kind, "subject": "", "name": name}));
    assert_eq!(alert("disk_full", "93%"), alert("disk_full", "94%"));
    assert_ne!(alert("disk_full", "93%"), alert("backup_failed", "93%"));
    assert_ne!(alert("backup_failed", "one"), alert("backup_failed", "two"));
}

#[test]
fn error_codes_stay_as_they_are() {
    for code in ["owner_exists", "request_rate_limited", "display_pairing_invalid"] {
        assert_eq!(norm(&json!({"code": code})), json!({"code": code}));
    }
    let long = "a".repeat(20) + "_" + &"b".repeat(22);
    assert_eq!(long.len(), 43);
    assert_eq!(norm(&json!({"code": long})), json!({"code": long}));
    assert_eq!(norm(&json!({"code": "rejected"})), json!({"code": "rejected"}));
}

#[test]
fn secrets_in_replies_are_masked() {
    assert_eq!(TOKEN.len(), 43);
    let reply = json!({
        "id": "0b6b2c1e-8d1f-4c55-9a43-3c2f6c3e9a10",
        "code": "BCDF2345",
        "proof": TOKEN,
        "expiresAt": 1_800_000_000,
    });
    assert_eq!(
        norm(&reply),
        json!({"id": "<id1>", "code": "<pairing code>", "proof": "<token>", "expiresAt": "<time>"})
    );
    assert_eq!(
        norm(&json!({"code": TOKEN, "expiresAt": 1})),
        json!({"code": "<token>", "expiresAt": "<time>"})
    );
    let key = format!("wpk_{TOKEN}");
    assert_eq!(
        norm(&json!({"secret": key, "key": {"hint": "JKL", "label": "Script"}})),
        json!({"secret": "<random>", "key": {"hint": "<random>", "label": "Script"}})
    );
    assert_eq!(norm(&json!([key])), json!(["<wpk_key>"]));
    assert_eq!(
        norm(&json!({"token": format!("wpa_{TOKEN}")})),
        json!({"token": "<wpa_key>"})
    );
}

#[test]
fn database_secrets_and_expiries_are_masked() {
    let row = json!({
        "verifier": "<blob 32 bytes 0123456789abcdef>",
        "code_digest": "<blob 32 bytes fedcba9876543210>",
        "token_verifier": "<blob 32 bytes 0000000000000001>",
        "expiry": 1_800_000_000,
        "hint": "WXYZ",
        "attempts": 0,
    });
    assert_eq!(
        norm(&row),
        json!({
            "verifier": "<random blob 32 bytes>",
            "code_digest": "<random blob 32 bytes>",
            "token_verifier": "<random blob 32 bytes>",
            "expiry": "<time>",
            "hint": "<random>",
            "attempts": 0,
        })
    );
    assert!(is_time_name("voice_turn_expiry"));
}

#[test]
fn cookies_keep_their_attributes() {
    let ids = &mut ids();
    let set =
        format!("wordperch-reader={TOKEN}; Max-Age=34560000; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING");
    assert_eq!(
        normalize_header("set-cookie", &set, ids),
        "wordperch-reader=<token>; Max-Age=34560000; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING"
    );
    let clear = "wordperch-reader=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/; HttpOnly";
    assert_eq!(normalize_header("set-cookie", clear, ids), clear);
    assert_eq!(
        normalize_header("set-cookie", "a=b; Expires=Fri, 18 Dec 2026 10:00:00 GMT; Secure", ids),
        "a=<token>; Expires=<time>; Secure"
    );
}

#[test]
fn redirects_and_rate_limits_are_masked() {
    let ids = &mut ids();
    assert_eq!(
        normalize_header(
            "location",
            "https://id.example/authorize?client_id=wordperch&state=abc&nonce=def&code_challenge=ghi&scope=openid",
            ids
        ),
        "https://id.example/authorize?client_id=wordperch&state=<random>&nonce=<random>&code_challenge=<random>&scope=openid"
    );
    assert_eq!(
        normalize_header("location", "/reader/?signin=signed_in", ids),
        "/reader/?signin=signed_in"
    );
    assert_eq!(normalize_header("x-ratelimit-reset", "1800000000", ids), "<time>");
    assert_eq!(normalize_header("x-ratelimit-remaining", "14", ids), "14");
    assert_eq!(normalize_header("retry-after", "57", ids), "<seconds>");
    assert_eq!(
        normalize_header("vary", "Origin, Accept-Encoding", ids),
        "accept-encoding, origin"
    );
    assert_eq!(normalize_header("cache-control", "no-store", ids), "no-store");
}

fn exchange(headers: &[(&str, &str)]) -> Exchange {
    Exchange {
        scenario: "s".into(),
        method: "POST".into(),
        target: "/api/v2/admin/keys".into(),
        operation: None,
        status: 429,
        headers: headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        body: Some(json!({"code": "api_key_limit"})),
        raw: None,
        problems: Vec::new(),
    }
}

#[test]
fn duplicated_headers_are_compared() {
    let twice = exchange(&[("cache-control", "no-store"), ("cache-control", "no-store")]);
    let once = exchange(&[("cache-control", "no-store")]);
    let found = exchanges(std::slice::from_ref(&twice), &[once], &mut ids(), &mut ids());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].what.contains("header cache-control"), "{}", found[0].what);
    assert!(
        exchanges(
            std::slice::from_ref(&twice),
            std::slice::from_ref(&twice),
            &mut ids(),
            &mut ids()
        )
        .is_empty()
    );
}

#[test]
fn only_a_waiting_or_running_backup_is_masked() {
    let listed = |state: &str, done: u64| {
        let mut e = exchange(&[]);
        e.body = Some(json!({"jobs": [
            {"kind": "backup", "state": state, "done": done, "total": 1, "actions": []},
            {"kind": "pdf_pages", "state": "running", "done": 3, "total": 9, "actions": ["pause"]},
        ]}));
        e
    };
    let (queued, running) = (open_backup(&listed("queued", 0)), open_backup(&listed("running", 1)));
    assert_eq!(queued.body, running.body);
    assert_eq!(queued.body.as_ref().unwrap()["jobs"][1]["done"], 3);
    assert_ne!(
        open_backup(&listed("done", 1)).body,
        open_backup(&listed("failed", 1)).body
    );
}

const PERIOD: u64 = 60;

fn counted(limit: u64, replies: &[(u64, u64)]) -> Vec<Exchange> {
    let reply = |(remaining, reset): &(u64, u64)| {
        let numbers = [limit, *remaining, *reset].map(|n| n.to_string());
        let mut e = exchange(&[
            ("x-ratelimit-limit", &numbers[0]),
            ("x-ratelimit-remaining", &numbers[1]),
            ("x-ratelimit-reset", &numbers[2]),
        ]);
        e.target = "/api/v2/pairings".into();
        e
    };
    replies.iter().map(reply).collect()
}

fn told(a: &[Exchange], b: &[Exchange]) -> Vec<String> {
    let one_way = exchanges(a, b, &mut ids(), &mut ids());
    let other_way = exchanges(b, a, &mut ids(), &mut ids());
    assert_eq!(one_way.len(), other_way.len(), "{one_way:?} {other_way:?}");
    one_way.into_iter().map(|difference| difference.what).collect()
}

#[test]
fn a_window_that_ends_on_one_server_only_is_no_difference() {
    let stays = counted(
        180,
        &[
            (118, 1000),
            (117, 1000),
            (116, 1000),
            (115, 1000),
            (179, 1090),
            (178, 1090),
        ],
    );
    let ends = counted(
        180,
        &[
            (118, 990),
            (179, 1050),
            (178, 1050),
            (177, 1050),
            (176, 1050),
            (175, 1050),
        ],
    );
    let found = told(&stays, &ends);
    assert!(found.is_empty(), "{found:?}");
    let next = counted(
        180,
        &[
            (118, 990),
            (179, 1050),
            (178, 1050),
            (177, 1050),
            (179, 1110),
            (178, 1110),
        ],
    );
    let found = told(&stays, &next);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_real_change_in_what_is_left_is_still_found() {
    let kept = counted(180, &[(118, 1000), (117, 1000), (116, 1000)]);
    for (why, changed) in [
        (
            "another count in the first window",
            counted(180, &[(117, 1000), (116, 1000), (115, 1000)]),
        ),
        (
            "a request that costs two",
            counted(180, &[(118, 1000), (116, 1000), (115, 1000)]),
        ),
        (
            "one that costs two in a new window",
            counted(180, &[(118, 990), (179, 990 + PERIOD), (177, 990 + PERIOD)]),
        ),
        (
            "one that costs nothing",
            counted(180, &[(118, 990), (179, 990 + PERIOD), (179, 990 + PERIOD)]),
        ),
        (
            "a new window that isn't full",
            counted(180, &[(118, 990), (150, 990 + PERIOD), (149, 990 + PERIOD)]),
        ),
        (
            "a window that ends early",
            counted(180, &[(118, 990), (179, 990 + PERIOD / 2), (178, 990 + PERIOD / 2)]),
        ),
    ] {
        assert!(!told(&kept, &changed).is_empty(), "{why}");
    }
    let both_new = counted(180, &[(118, 1000), (179, 1000 + PERIOD)]);
    let half_new = counted(180, &[(118, 1000), (90, 1000 + PERIOD)]);
    assert!(
        !told(&both_new, &half_new).is_empty(),
        "a full window beside a half one"
    );
}

#[test]
fn another_limit_is_found_in_any_window() {
    let kept = counted(180, &[(118, 1000), (117, 1000)]);
    let raised = counted(200, &[(118, 990), (199, 990 + PERIOD)]);
    let found = told(&kept, &raised);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|what| what.contains("x-ratelimit-limit")), "{found:?}");
}

fn listed(scenario: &str, target: &str, body: Value) -> Exchange {
    Exchange {
        scenario: scenario.to_owned(),
        method: "GET".to_owned(),
        target: target.to_owned(),
        operation: None,
        status: 200,
        headers: Vec::new(),
        body: Some(body),
        raw: None,
        problems: Vec::new(),
    }
}

fn uuid(side: u32, n: u32) -> String {
    format!("{side:08x}-0000-4000-8000-{n:012x}")
}

fn job(id: &str, title: &str) -> Value {
    json!({"id": id, "kind": "catalog_sync", "title": title})
}

fn run_with_an_extra_job(side: u32, extra: bool) -> Recording {
    let extra_job = extra.then(|| job(&uuid(side, 900), "An extra sync"));
    let jobs: Vec<Value> = extra_job.into_iter().chain([job(&uuid(side, 1), "Sync")]).collect();
    let mut exchanges = vec![listed("jobs", "/api/v2/admin/jobs", json!({"jobs": jobs}))];
    for n in 2..200 {
        let id = uuid(side, n);
        exchanges.push(listed("keys", "/api/v2/admin/keys", json!({"id": id})));
        exchanges.push(listed(
            "keys",
            &format!("/api/v2/admin/keys/{id}"),
            json!({"sync": uuid(side, 1)}),
        ));
    }
    let rows = |items: &[Value]| items.iter().filter_map(Value::as_object).cloned().collect::<Vec<_>>();
    let unseen: Vec<Value> = (300..320).map(|n| json!({"id": uuid(side, n)})).collect();
    Recording {
        server: format!("rust-{side}"),
        exchanges,
        database: [
            ("server_job".to_owned(), rows(&jobs)),
            ("z_later".to_owned(), rows(&unseen)),
        ]
        .into(),
    }
}

#[test]
fn one_extra_job_is_said_where_it_is_and_nothing_follows_from_it() {
    let (with, without) = (run_with_an_extra_job(1, true), run_with_an_extra_job(2, false));
    let found: Vec<String> = recordings(&with, &without, 5).into_iter().map(|d| d.what).collect();
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(
        found[0].contains("/jobs (2 items vs 1; only the first has") && found[0].contains("An extra sync"),
        "{found:#?}"
    );
    assert!(
        found[1].contains("server_job: only the first server has") && found[1].contains("An extra sync"),
        "{found:#?}"
    );
    let same = recordings(&run_with_an_extra_job(1, false), &without, 5);
    assert!(same.is_empty(), "{same:#?}");
}

#[test]
fn an_id_that_points_elsewhere_is_still_found_after_a_difference() {
    let run = |side: u32, extra: bool, wrong: bool| {
        let mut run = run_with_an_extra_job(side, extra);
        let last = uuid(side, if wrong { 150 } else { 151 });
        run.exchanges
            .push(listed("last", "/api/v2/me", json!({"current": last})));
        run
    };
    let found: Vec<String> = exchanges(
        &run(1, true, false).exchanges,
        &run(2, false, true).exchanges,
        &mut ids(),
        &mut ids(),
    )
    .into_iter()
    .map(|d| d.scenario)
    .collect();
    assert_eq!(found, ["jobs", "last"]);
}

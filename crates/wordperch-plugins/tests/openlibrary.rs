//! Open Library rewritten as a WebAssembly component on the SDK (#269, slice 5), in the host: the committed
//! `plugins/open-library/openlibrary.wasm` against Kotlin's ten vectors (`tests/fixtures/plugins/openlibrary`), with
//! `rust.json`'s decided difference. For each book query: the requests it sends, the `plugin_storage` rows it writes
//! (the same keys and values Kotlin's plugin wrote, so a rollback keeps the cache), what it logs, its candidates and its
//! book-facts view. HTTP is `Recorded`: a request with no recorded answer fails the test, so nothing reaches
//! openlibrary.org, and the permission is granted only to this recorded host.
#![allow(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use common::Lab;
use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_api::types::PluginStatus;
use wordperch_plugins::bindings::exports::wordperch::plugin::metadata::{BookQuery, MetadataCandidate};
use wordperch_plugins::bindings::exports::wordperch::plugin::views::ViewRequest;
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, Caller as WitCaller};
use wordperch_plugins::http::Method;
use wordperch_plugins::{Caller, LOOKUP_TIMEOUT, RENDER_TIMEOUT, Running};
use wordperch_store::DATABASE_FILE;

const ID: &str = "openlibrary";
const PERMISSIONS: &[&str] = &["library:read", "network:openlibrary.org", "storage"];
/// The lab's clock, which is also the time Kotlin's vectors write into every cache row.
const NOW: i64 = 1_766_000_000;
/// A reader's id for these tests (the `5eef5000-` seed prefix).
const READER: &str = "5eef5000-0000-4000-8000-00000000000a";

fn vectors() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/plugins/openlibrary")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(vectors().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A committed package outside `plugins/fixtures`, checked against the digest `plugins/fixtures/build` recorded.
pub(crate) fn shipped(file: &str) -> Arc<[u8]> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fixtures");
    let bytes = std::fs::read(fixtures.join(file)).expect("the package");
    let sums = std::fs::read_to_string(fixtures.join("SHA256SUMS")).expect("SHA256SUMS");
    let line = sums
        .lines()
        .find(|line| line.ends_with(&format!("  {file}")))
        .expect("its digest");
    assert_eq!(
        &line[..64],
        wordperch_plugins::package::sha256(&bytes),
        "{file} differs from SHA256SUMS"
    );
    bytes.into()
}

/// Every case of `cases.json`, each with the fields `rust.json` replaces for it.
fn cases() -> Vec<Value> {
    let vectors: Value = serde_json::from_str(&read("cases.json")).unwrap();
    assert_eq!(vectors["cacheSeconds"], 30 * 24 * 3600);
    let rust: Value = serde_json::from_str(&read("rust.json")).unwrap();
    let mut cases = vectors["cases"].as_array().unwrap().clone();
    for difference in rust["differences"].as_array().unwrap() {
        let case = cases
            .iter_mut()
            .find(|c| c["name"] == difference["case"])
            .expect("a case");
        for (field, value) in difference.as_object().unwrap() {
            if field != "case" && field != "why" {
                case[field] = value.clone();
            }
        }
    }
    assert_eq!(cases.len(), 10);
    cases
}

fn query(case: &Value) -> BookQuery {
    let q = &case["query"];
    BookQuery {
        title: q["title"].as_str().unwrap().into(),
        authors: q["authors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().into())
            .collect(),
        isbn: q["isbn"].as_str().map(str::to_owned),
        language: None,
    }
}

/// A candidate as the vectors write it.
fn candidate(c: &MetadataCandidate) -> Value {
    json!({
        "reference": c.reference, "title": c.title, "authors": c.authors, "description": c.description,
        "firstPublishedYear": c.first_published_year, "subjects": c.subjects, "isbn13": c.isbn13,
        "pageCount": c.page_count, "link": c.link,
    })
}

async fn running(lab: &Lab) -> Arc<Running> {
    let info = lab
        .host
        .install(shipped("../open-library/openlibrary.wasm"))
        .await
        .unwrap();
    assert_eq!(
        (info.file.as_str(), info.version.as_str()),
        ("openlibrary.wasm", "2.0.0")
    );
    let permissions: Vec<String> = PERMISSIONS.iter().map(|p| (*p).to_owned()).collect();
    let info = lab.host.approve(ID, &permissions).await.unwrap();
    assert_eq!((info.status, info.problem), (PluginStatus::Active, None));
    lab.host.plugin(ID).expect("running")
}

fn put_row(lab: &Lab, key: &str, value: &str) {
    let db = Connection::open(lab.dir.path().join(DATABASE_FILE)).unwrap();
    db.execute(
        "INSERT INTO plugin_storage(plugin_id, key, value, updated_at) VALUES (?, ?, ?, 0)",
        [ID, key, value],
    )
    .unwrap();
}

fn rows(lab: &Lab) -> BTreeMap<String, String> {
    let db = Connection::open(lab.dir.path().join(DATABASE_FILE)).unwrap();
    let mut select = db
        .prepare("SELECT key, value FROM plugin_storage WHERE plugin_id = ?")
        .unwrap();
    select
        .query_map([ID], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The cache key Kotlin's plugin used: `search:` and the SHA-256 of the search address.
fn cache_key(url: &str) -> String {
    format!("search:{}", wordperch_plugins::package::sha256(url.as_bytes()))
}

fn view_request(query: BookQuery) -> ViewRequest {
    ViewRequest {
        caller: WitCaller {
            role: Access::Reader,
            reader_id: Some(READER.into()),
        },
        book: Some(query),
        book_id: Some("b1".into()),
        href: None,
    }
}

/// Fills the cache as the case says: Kotlin's isbn answer, a minute or a month and a minute old.
fn prefill(lab: &Lab, case: &Value) -> BTreeMap<String, String> {
    let at = match case["cache"].as_str().unwrap() {
        "fresh" => NOW - 60,
        "stale" => NOW - 30 * 24 * 3600 - 60,
        _ => return BTreeMap::new(),
    };
    let url = "https://openlibrary.org/search.json?limit=5&fields=key,title,author_name,first_publish_year,subject,isbn,number_of_pages_median&isbn=9780000000002";
    let value = json!({"at": at, "body": read("responses/isbn-hit.json")}).to_string();
    put_row(lab, &cache_key(url), &value);
    rows(lab)
}

async fn check(case: &Value) {
    let name = case["name"].as_str().unwrap();
    let lab = Lab::new(|_| {});
    let running = running(&lab).await;
    let before = prefill(&lab, case);
    let requests = case["requests"].as_array().unwrap();
    if let Some(response) = case["response"].as_str() {
        let status = u16::try_from(case["status"].as_u64().unwrap()).unwrap();
        for sent in requests {
            let body = read(&format!("responses/{response}"));
            lab.http
                .answer(Method::Get, sent["url"].as_str().unwrap(), status, &body, &[]);
        }
    }

    let found = running.lookup(ID, &query(case), LOOKUP_TIMEOUT).await;
    let sent: Vec<Value> = lab
        .http
        .sent()
        .iter()
        .map(|s| {
            let headers: BTreeMap<_, _> = s.headers.iter().filter(|(k, _)| k != "User-Agent").cloned().collect();
            json!({"url": s.url, "headers": headers})
        })
        .collect();
    assert_eq!(Value::from(sent), Value::from(requests.clone()), "{name}: requests");
    let stored: Vec<Value> = rows(&lab)
        .into_iter()
        .filter(|(k, v)| before.get(k) != Some(v))
        .map(|(key, value)| json!({"key": key, "value": value}))
        .collect();
    assert_eq!(Value::from(stored), case["stored"], "{name}: stored");
    let logged: Vec<String> = lab.logged().into_iter().filter_map(|line| kotlin_log(&line)).collect();
    assert_eq!(json!(logged), case["log"], "{name}: log");
    if case["failed"] == true {
        assert!(found.is_err(), "{name}: {found:?}");
        return;
    }
    let candidates: Vec<Value> = found.unwrap().iter().map(candidate).collect();
    assert_eq!(Value::from(candidates), case["candidates"], "{name}: candidates");

    let reader = Caller::Reader(READER.into());
    let facts = running
        .render(&reader, "book-facts", view_request(query(case)), RENDER_TIMEOUT)
        .await
        .unwrap();
    assert_eq!(
        facts.map_or(Value::Null, Value::from),
        case["bookFacts"],
        "{name}: book facts"
    );
    assert_eq!(lab.http.unrecorded(), Vec::<String>::new(), "{name}");
}

/// A host log line as the vectors write Kotlin's: `info <message>` or `warn <message>`.
fn kotlin_log(line: &str) -> Option<String> {
    if let Some(message) = line.strip_prefix("plugin openlibrary: ") {
        Some(format!("info {message}"))
    } else {
        line.strip_prefix("plugin openlibrary warning: ")
            .map(|message| format!("warn {message}"))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_vectors_cases_answer_as_kotlins_plugin_did() {
    for case in cases() {
        check(&case).await;
    }
}

/// A cache row Kotlin's plugin wrote is read as it is: after a rollback and an upgrade, nothing is fetched again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_row_kotlin_wrote_is_served_from_the_cache() {
    let lab = Lab::new(|_| {});
    let running = running(&lab).await;
    let isbn = cases().into_iter().find(|c| c["name"] == "isbn").unwrap();
    let row = &isbn["stored"][0];
    put_row(&lab, row["key"].as_str().unwrap(), row["value"].as_str().unwrap());
    let found = running.lookup(ID, &query(&isbn), LOOKUP_TIMEOUT).await.unwrap();
    assert_eq!(
        Value::from(found.iter().map(candidate).collect::<Vec<_>>()),
        isbn["candidates"]
    );
    assert!(lab.http.sent().is_empty(), "served from Kotlin's row");
    assert!(
        running
            .lookup("another-source", &query(&isbn), LOOKUP_TIMEOUT)
            .await
            .unwrap()
            .is_empty()
    );
}

/// The decided difference: a 200 answer that isn't JSON is not cached, so the next lookup asks again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_answer_that_isnt_json_is_not_cached() {
    let lab = Lab::new(|_| {});
    let running = running(&lab).await;
    let case = cases().into_iter().find(|c| c["name"] == "not JSON").unwrap();
    let url = case["requests"][0]["url"].as_str().unwrap();
    lab.http
        .answer(Method::Get, url, 200, &read("responses/unavailable.html"), &[]);
    for _ in 0..2 {
        assert!(running.lookup(ID, &query(&case), LOOKUP_TIMEOUT).await.is_err());
    }
    assert_eq!(lab.http.sent().len(), 2);
    assert!(rows(&lab).is_empty());
}

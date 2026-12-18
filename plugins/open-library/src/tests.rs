//! Open Library against Kotlin's vectors (`tests/fixtures/plugins/openlibrary/cases.json`), natively in the SDK's
//! test host: for each of the ten book queries, the requests it sends, the rows it keeps, what it logs, its candidates
//! and its book-facts view, with `rust.json`'s decided differences. Only recorded synthetic answers: a request with
//! no recorded answer fails the test, so nothing reaches openlibrary.org.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_plugin::test_host::{Logged, Recorded, TestHost};
use wordperch_plugin::{BookQuery, Caller, MetadataCandidate, ViewRequest};

use crate::search::{CACHE_SECONDS, cache_key, cache_value, url};
use crate::{BOOK_FACTS, OpenLibrary, SOURCE, book_facts};

const MANIFEST: &str = include_str!("../plugin.json");
/// The time Kotlin's vectors write into every cache row.
const NOW: i64 = 1_766_000_000;

fn vectors() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/plugins/openlibrary")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(vectors().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[derive(Deserialize)]
struct Vectors {
    #[serde(rename = "cacheSeconds")]
    cache_seconds: i64,
    cases: Vec<Value>,
}

#[derive(Deserialize)]
struct Query {
    title: String,
    authors: Vec<String>,
    isbn: Option<String>,
}

#[derive(Deserialize)]
struct Sent {
    url: String,
    headers: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Stored {
    key: String,
    value: String,
}

/// One case of `cases.json`, with `rust.json`'s replacements applied.
#[derive(Deserialize)]
struct Case {
    name: String,
    query: Query,
    response: Option<String>,
    status: u16,
    cache: String,
    requests: Vec<Sent>,
    stored: Vec<Stored>,
    log: Vec<String>,
    #[serde(default)]
    candidates: Option<Value>,
    #[serde(default, rename = "bookFacts")]
    book_facts: Option<Value>,
    #[serde(default)]
    failed: bool,
}

/// Every case, each with the fields `rust.json` replaces for it.
fn cases() -> Vec<Case> {
    let vectors: Vectors = serde_json::from_str(&read("cases.json")).expect("cases.json");
    assert_eq!(vectors.cache_seconds, CACHE_SECONDS);
    let differences: Value = serde_json::from_str(&read("rust.json")).expect("rust.json");
    let differences = differences["differences"].as_array().expect("differences").clone();
    let cases: Vec<Case> = vectors
        .cases
        .into_iter()
        .map(|mut case| {
            let name = case["name"].clone();
            for difference in differences.iter().filter(|d| d["case"] == name) {
                for (field, value) in difference.as_object().expect("an object") {
                    if field != "case" && field != "why" {
                        case[field] = value.clone();
                    }
                }
            }
            serde_json::from_value(case).expect("a case")
        })
        .collect();
    assert_eq!(cases.len(), 10);
    for difference in &differences {
        assert!(
            cases.iter().any(|c| difference["case"] == c.name.as_str()),
            "{difference}"
        );
    }
    cases
}

fn query(case: &Case) -> BookQuery {
    BookQuery {
        title: case.query.title.clone(),
        authors: case.query.authors.clone(),
        isbn: case.query.isbn.clone(),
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

/// A host whose clock reads [`NOW`], with the case's cached row and its recorded answer.
fn host(case: &Case) -> (TestHost<OpenLibrary>, BTreeMap<String, String>) {
    let host = TestHost::<OpenLibrary>::new(MANIFEST);
    host.set_clock(NOW);
    let earlier = match case.cache.as_str() {
        "fresh" => Some(NOW - 60),
        "stale" => Some(NOW - CACHE_SECONDS - 60),
        _ => None,
    };
    let host = match (earlier, url(&query(case))) {
        (Some(at), Some(url)) => {
            host.with_storage(&cache_key(&url), &cache_value(at, &read("responses/isbn-hit.json")))
        }
        _ => host,
    };
    if let Some(response) = &case.response {
        for sent in &case.requests {
            host.record(Recorded::get(
                &sent.url,
                case.status,
                &read(&format!("responses/{response}")),
            ));
        }
    }
    let before = host.storage();
    (host, before)
}

#[test]
fn the_vectors_cases_answer_as_kotlin_does() {
    for case in cases() {
        let name = &case.name;
        let (host, before) = host(&case);
        let found = host.lookup(SOURCE, query(&case));

        let sent: Vec<(String, BTreeMap<String, String>)> = host
            .sent()
            .into_iter()
            .map(|s| {
                let headers = s.headers.into_iter().filter(|(n, _)| n != "User-Agent").collect();
                (s.url, headers)
            })
            .collect();
        let expected: Vec<_> = case
            .requests
            .iter()
            .map(|r| (r.url.clone(), r.headers.clone()))
            .collect();
        assert_eq!(sent, expected, "{name}: requests");

        let after = host.storage();
        let stored: Vec<(&String, &String)> = after.iter().filter(|(k, v)| before.get(*k) != Some(*v)).collect();
        let expected: Vec<_> = case.stored.iter().map(|s| (&s.key, &s.value)).collect();
        assert_eq!(stored, expected, "{name}: stored");

        let logged: Vec<String> = host
            .logs()
            .into_iter()
            .map(|line| match line {
                Logged::Info(m) => format!("info {m}"),
                Logged::Warn(m) => format!("warn {m}"),
            })
            .collect();
        assert_eq!(logged, case.log, "{name}: log");

        match found {
            Err(_) => assert!(case.failed, "{name}: failed, and Kotlin's didn't"),
            Ok(found) => {
                assert!(!case.failed, "{name}: answered, and Kotlin's failed");
                let candidates: Vec<Value> = found.iter().map(candidate).collect();
                assert_eq!(Some(Value::from(candidates)), case.candidates, "{name}: candidates");
                let facts = found.first().map(|c| Value::from(book_facts(c).to_json()));
                assert_eq!(
                    facts.unwrap_or(Value::Null),
                    case.book_facts.unwrap_or(Value::Null),
                    "{name}: view"
                );
            }
        }
    }
}

fn reader_request(book: Option<BookQuery>) -> ViewRequest {
    ViewRequest::new(Caller::reader("5eef5000-0000-4000-8000-00000000000a")).with_book("b1", book)
}

#[test]
fn the_view_shows_the_first_candidate_and_keeps_to_the_limits() {
    let isbn = cases().into_iter().find(|c| c.name == "isbn").expect("the isbn case");
    let (host, _) = host(&isbn);
    let node = host
        .render(BOOK_FACTS, reader_request(Some(query(&isbn))))
        .expect("rendered")
        .expect("a view");
    assert_eq!(Some(Value::from(node.to_json())), isbn.book_facts);
    assert_eq!(host.problems(BOOK_FACTS, &node), Vec::<String>::new());
    // The second look is the cache's: one request in all.
    host.render(BOOK_FACTS, reader_request(Some(query(&isbn))))
        .expect("rendered");
    assert_eq!(host.sent().len(), 1);
    // Without the book's details (no `library:read` row for it) there is nothing to show.
    assert_eq!(host.render(BOOK_FACTS, reader_request(None)), Ok(None));
}

#[test]
fn a_match_without_details_says_so() {
    let bare = MetadataCandidate {
        reference: "openlibrary:/works/OL5EEF009W".into(),
        title: None,
        authors: Vec::new(),
        description: None,
        first_published_year: None,
        subjects: Vec::new(),
        isbn13: None,
        page_count: None,
        link: None,
    };
    assert_eq!(
        book_facts(&bare).to_json(),
        r#"{"type":"section","title":"Open Library","children":[{"type":"text","text":"Open Library has no further details for this book.","style":"SECONDARY"}],"footnote":"Suggested by openlibrary.org. Your library's details are unchanged."}"#
    );
}

/// A row Kotlin kept for an answer that wasn't JSON, or a row that can't be read, is fetched again and replaced.
#[test]
fn an_unreadable_cached_answer_is_fetched_again() {
    let query = BookQuery {
        title: "Broken Answer".into(),
        authors: Vec::new(),
        isbn: None,
        language: None,
    };
    let address = url(&query).expect("a search");
    let key = cache_key(&address);
    for row in [
        cache_value(NOW - 60, &read("responses/unavailable.html")),
        "not a row".into(),
    ] {
        let host = TestHost::<OpenLibrary>::new(MANIFEST)
            .with_storage(&key, &row)
            .with_answer(Recorded::get(&address, 200, &read("responses/empty.json")));
        host.set_clock(NOW);
        assert_eq!(host.lookup(SOURCE, query.clone()), Ok(Vec::new()));
        assert_eq!(host.sent().len(), 1);
        assert_eq!(host.storage()[&key], cache_value(NOW, &read("responses/empty.json")));
    }
}

#[test]
fn quoted_and_missing_numbers_read_as_kotlin_reads_them() {
    let found = crate::search::parse_search(
        r#"{"docs":[{"key":"/works/A","first_publish_year":"1999","number_of_pages_median":null,"isbn":["123"]}]}"#,
    )
    .expect("read");
    assert_eq!((found[0].first_published_year, found[0].page_count), (Some(1999), None));
    for refused in [
        r#"{"docs":[{"key":"/works/A","first_publish_year":1.5}]}"#,
        r#"{"docs":[{"key":"/works/A","first_publish_year":3000000000}]}"#,
        r#"{"docs":[{"key":"/works/A","subject":null}]}"#,
        r#"{"docs":null}"#,
        "[]",
    ] {
        assert!(crate::search::parse_search(refused).is_err(), "{refused}");
    }
    assert_eq!(crate::search::parse_search("{}"), Ok(Vec::new()));
}

#[test]
fn the_manifest_is_one_the_server_accepts() {
    let (manifest, report) = wordperch_plugin::manifest::check(MANIFEST);
    assert!(report.ok(), "{report:?}");
    let manifest = manifest.expect("a manifest");
    assert_eq!(manifest.id, "openlibrary");
    assert_eq!(
        manifest.permissions,
        ["library:read", "network:openlibrary.org", "storage"]
    );
    let host = TestHost::<OpenLibrary>::new(MANIFEST);
    let started = host.start().expect("started");
    assert_eq!(started.metadata_sources.len(), 1);
    assert_eq!(started.views.len(), 1);
}

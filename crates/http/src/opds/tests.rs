use std::path::Path;

use super::{
    ACQUISITION, Book, Feed, NAVIGATION, Navigation, REALM, SEARCH_TYPE, basic, content_type, file_name, number,
    open_search, segment, sign_in,
};
use serde_json::Value;
use wordperch_core::language::Language;

fn vectors() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/opds/vectors.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

fn optional(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn feed(case: &Value) -> Feed {
    let mut feed = Feed::new(
        case["base"].as_str().unwrap(),
        case["path"].as_str().unwrap(),
        case["id"].as_str().unwrap(),
        case["title"].as_str().unwrap(),
        case["kind"].as_str().unwrap(),
        case["now"].as_i64().unwrap().div_euclid(1000),
    );
    for link in case["links"].as_array().unwrap() {
        feed.link(&text(&link[0]), text(&link[1]), link[2].as_str());
    }
    for n in case["navigation"].as_array().unwrap() {
        feed.navigation(Navigation {
            id: text(&n["id"]),
            title: text(&n["title"]),
            about: text(&n["about"]),
            target: text(&n["target"]),
            kind: text(&n["kind"]),
            rel: text(&n["rel"]),
            cover: optional(&n["cover"]),
        });
    }
    for b in case["books"].as_array().unwrap() {
        feed.book(Book {
            id: text(&b["id"]),
            title: text(&b["title"]),
            library: text(&b["library"]),
            author: optional(&b["author"]),
            series: optional(&b["series"]),
            number: b["number"].as_f64(),
            year: b["year"].as_i64().map(|y| i32::try_from(y).unwrap()),
        });
    }
    feed
}

#[test]
fn feeds_are_written_as_the_jdk_writes_them() {
    let vectors = vectors();
    for case in vectors["feeds"].as_array().unwrap() {
        assert_eq!(feed(case).render(), text(&case["xml"]), "{}", case["name"]);
    }
    for case in vectors["openSearch"].as_array().unwrap() {
        assert_eq!(
            open_search(case["base"].as_str().unwrap(), Language::English),
            text(&case["xml"])
        );
    }
}

#[test]
fn segments_names_numbers_and_passwords_match_the_vectors() {
    let vectors = vectors();
    for case in vectors["segments"].as_array().unwrap() {
        assert_eq!(
            segment(case["input"].as_str().unwrap()),
            text(&case["output"]),
            "{case}"
        );
    }
    for case in vectors["fileNames"].as_array().unwrap() {
        assert_eq!(
            file_name(case["title"].as_str().unwrap()),
            text(&case["fileName"]),
            "{case}"
        );
    }
    for case in vectors["numbers"].as_array().unwrap() {
        let expected = text(&case["text"]);
        assert_eq!(
            format!("{} · ", number(case["value"].as_f64().unwrap())),
            expected,
            "{case}"
        );
    }
    for case in vectors["basic"].as_array().unwrap() {
        let expected = optional(&case["login"]).zip(optional(&case["secret"]));
        assert_eq!(basic(case["header"].as_str()), expected, "{case}");
    }
}

#[test]
fn served_headers_are_the_routes_constants() {
    let vectors = vectors();
    let served = vectors["served"].as_array().unwrap();
    let header = |record: &Value, name: &str| -> Vec<String> {
        record["headers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| h[0] == name)
            .map(|h| text(&h[1]))
            .collect()
    };
    let find = |path: &str| served.iter().find(|r| r["path"] == path).unwrap();
    assert_eq!(header(find(""), "content-type"), [content_type(NAVIGATION)]);
    assert_eq!(header(find("recent"), "content-type"), [content_type(ACQUISITION)]);
    assert_eq!(header(find("search.xml"), "content-type"), [content_type(SEARCH_TYPE)]);
    let refused: Vec<&Value> = served.iter().filter(|r| r["status"] == 401).collect();
    assert!(refused.len() >= 4);
    for record in refused {
        assert_eq!(header(record, "www-authenticate"), [REALM]);
        assert_eq!(header(record, "content-type"), ["text/plain; charset=UTF-8"]);
        assert_eq!(text(&record["body"]), sign_in(Language::English));
    }
}

#[test]
fn a_reading_app_is_told_in_its_language() {
    let search = open_search("https://books.example.org", Language::Spanish);
    assert!(
        search.contains("Busca los libros que puedes leer en WordPerch"),
        "{search}"
    );
    assert!(sign_in(Language::Spanish).starts_with("Inicia sesión"));
}

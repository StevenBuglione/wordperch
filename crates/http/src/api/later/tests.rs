use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use regex::Regex;
use serde_json::Value;

use super::super::account::ok;
use super::super::failure::failure_status;
use super::super::support::{Refused, error};
use super::{NEVER_STORABLE, SAID_AS_THEY_ARE, told};

const SHARED: &str = include_str!("../../../../../tests/fixtures/waiting-writes.json");

fn shared(list: &str) -> Vec<String> {
    let lists: Value = serde_json::from_str(SHARED).unwrap();
    lists[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap().to_owned())
        .collect()
}

fn sources(folder: &Path, into: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            into.push_str(&fs::read_to_string(&path).unwrap());
        }
    }
}

fn every_code() -> BTreeSet<String> {
    let mut written = String::new();
    for domain in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap() {
        let source = domain.unwrap().path().join("src");
        if source.is_dir() {
            sources(&source, &mut written);
        }
    }
    let answered = Regex::new(r#"(?:Failure\(|(?:error|json)\(\s*[\w:]+,)\s*"([a-z][a-z0-9_]+)""#).unwrap();
    let listed = Regex::new(r#""([a-z][a-z0-9_]+)""#).unwrap();
    answered
        .captures_iter(&written)
        .chain(listed.captures_iter(include_str!("../failure.rs")))
        .map(|found| found[1].to_owned())
        .chain(["a_code_from_tomorrow".to_owned()])
        .collect()
}

fn said(reply: &Response) -> (u16, String) {
    let code = reply.extensions().get::<Refused>().map(|refused| refused.0.clone());
    (reply.status().as_u16(), code.unwrap_or_default())
}

#[test]
fn the_app_and_the_server_agree_on_what_ends_the_wait() {
    assert_eq!(shared("neverStorable"), NEVER_STORABLE);
    assert_eq!(shared("saidAsTheyAre"), SAID_AS_THEY_ARE);
}

#[test]
fn every_refusal_that_is_not_about_the_item_means_later() {
    let every = every_code();
    assert!(every.len() > 450, "{}", every.len());
    let (never, as_they_are) = (shared("neverStorable"), shared("saidAsTheyAre"));
    for code in every {
        let table = failure_status(&code).unwrap_or(401);
        for status in [table, 400, 401, 403, 404, 409, 422, 429, 500, 503] {
            let answered = said(&told(error(StatusCode::from_u16(status).unwrap(), &code)));
            let stays = never.contains(&code) || as_they_are.contains(&code) || status >= 500;
            let expected = if stays {
                (status, code.clone())
            } else {
                (503, "reader_unavailable".to_owned())
            };
            assert_eq!(answered, expected, "{status} {code}");
        }
    }
}

#[test]
fn a_reply_that_is_no_refusal_stays_and_a_limit_says_how_long() {
    let saved = told(ok(&Value::Null));
    assert_eq!(said(&saved), (200, String::new()));
    let mut limited = error(StatusCode::TOO_MANY_REQUESTS, "request_rate_limited");
    limited
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("7"));
    let later = told(limited);
    assert_eq!(said(&later).0, 503);
    assert_eq!(later.headers()[header::RETRY_AFTER], "7");
}

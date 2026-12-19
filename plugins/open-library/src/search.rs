use std::fmt::Write as _;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use wordperch_plugin::{BookQuery, HttpError, MetadataCandidate, clock, http, log, sha256, storage, text};

pub(crate) const CACHE_SECONDS: i64 = 30 * 24 * 3600;

const SEARCH: &str = "https://openlibrary.org/search.json?limit=5&fields=key,title,author_name,first_publish_year,subject,isbn,number_of_pages_median";

pub(crate) fn url(query: &BookQuery) -> Option<String> {
    if text::blank(&query.title) && query.isbn.is_none() {
        return None;
    }
    let mut url = String::from(SEARCH);
    if let Some(isbn) = &query.isbn {
        push(&mut url, "isbn", isbn);
    } else {
        push(&mut url, "title", &query.title);
        if let Some(author) = query.authors.first() {
            push(&mut url, "author", author);
        }
    }
    Some(url)
}

fn push(url: &mut String, name: &str, value: &str) {
    url.push('&');
    url.push_str(name);
    url.push('=');
    url.push_str(&encode(value));
}

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

pub(crate) fn cache_key(url: &str) -> String {
    format!("search:{}", sha256::hex(url.as_bytes()))
}

pub(crate) fn cache_value(at: i64, body: &str) -> String {
    let body = serde_json::to_string(body).unwrap_or_default();
    format!(r#"{{"at":{at},"body":{body}}}"#)
}

pub(crate) fn search(query: &BookQuery) -> Result<Vec<MetadataCandidate>, String> {
    let Some(url) = url(query) else {
        return Ok(Vec::new());
    };
    let key = cache_key(&url);
    let now = clock::now_seconds();
    if let Some(candidates) = cached(&key, now) {
        return Ok(candidates);
    }
    let answer = http::get(&url, &[("Accept", "application/json")]).map_err(failure)?;
    if answer.status != 200 {
        log::warn(&format!("openlibrary.org answered {}", answer.status));
        return Ok(Vec::new());
    }
    let candidates = parse_search(&answer.body)?;
    storage::put(&key, &cache_value(now, &answer.body))?;
    Ok(candidates)
}

fn cached(key: &str, now: i64) -> Option<Vec<MetadataCandidate>> {
    #[derive(Deserialize)]
    struct Cached {
        at: i64,
        body: String,
    }
    let cached: Cached = serde_json::from_str(&storage::get(key)?).ok()?;
    if now.wrapping_sub(cached.at) >= CACHE_SECONDS {
        return None;
    }
    parse_search(&cached.body).ok()
}

fn failure(error: HttpError) -> String {
    match error {
        HttpError::Refused(reason) | HttpError::Failed(reason) => format!("openlibrary.org: {reason}"),
        HttpError::Timeout => "openlibrary.org took too long".into(),
    }
}

#[derive(Deserialize)]
struct Doc {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    author_name: Vec<String>,
    #[serde(default, deserialize_with = "int")]
    first_publish_year: Option<i32>,
    #[serde(default)]
    subject: Vec<String>,
    #[serde(default)]
    isbn: Vec<String>,
    #[serde(default, deserialize_with = "int")]
    number_of_pages_median: Option<i32>,
}

fn int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    let number = match Value::deserialize(deserializer)? {
        Value::Null => return Ok(None),
        Value::Number(number) => number.as_i64(),
        Value::String(quoted) => {
            let digits = quoted.strip_prefix('-').unwrap_or(&quoted);
            let whole = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            whole.then(|| quoted.parse::<i64>().ok()).flatten()
        }
        Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    };
    number
        .and_then(|n| i32::try_from(n).ok())
        .map(Some)
        .ok_or_else(|| D::Error::custom("expected a whole number"))
}

pub(crate) fn parse_search(body: &str) -> Result<Vec<MetadataCandidate>, String> {
    let refused =
        |reason: &dyn std::fmt::Display| format!("openlibrary.org's answer isn't the JSON expected: {reason}");
    let Value::Object(mut answer) = serde_json::from_str(body).map_err(|e| refused(&e))? else {
        return Err(refused(&"not an object"));
    };
    let docs = match answer.remove("docs") {
        None => Vec::new(),
        Some(Value::Array(docs)) => docs,
        Some(_) => return Err(refused(&"docs is not a list")),
    };
    let mut candidates = Vec::new();
    for doc in docs {
        if !doc.is_object() {
            return Err(refused(&"a doc is not an object"));
        }
        let doc: Doc = serde_json::from_value(doc).map_err(|e| refused(&e))?;
        candidates.extend(candidate(doc));
    }
    Ok(candidates)
}

fn candidate(doc: Doc) -> Option<MetadataCandidate> {
    let key = doc.key?;
    let mut subjects: Vec<String> = Vec::new();
    for subject in doc.subject {
        if subjects.len() == 12 {
            break;
        }
        if text::length(&subject) <= 40 && !subjects.contains(&subject) {
            subjects.push(subject);
        }
    }
    Some(MetadataCandidate {
        reference: format!("openlibrary:{key}"),
        title: doc.title,
        authors: doc.author_name,
        description: None,
        first_published_year: doc.first_publish_year,
        subjects,
        isbn13: doc.isbn.into_iter().find(|isbn| text::length(isbn) == 13),
        page_count: doc.number_of_pages_median,
        link: Some(format!("https://openlibrary.org{key}")),
    })
}

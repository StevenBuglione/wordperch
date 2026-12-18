//! Kotlin's `OpenLibraryClient`, ported: the search URL, the 30-day cache in the plugin's storage and `parseSearch`.
//! The URL, the cache key and the cache value are byte for byte Kotlin's, so either plugin reads the other's rows.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use wordperch_plugin::{BookQuery, HttpError, MetadataCandidate, clock, http, log, sha256, storage, text};

/// How long an answer is kept: 30 days.
pub(crate) const CACHE_SECONDS: i64 = 30 * 24 * 3600;

const SEARCH: &str = "https://openlibrary.org/search.json?limit=5&fields=key,title,author_name,first_publish_year,subject,isbn,number_of_pages_median";

/// The search for `query`, or none when there is nothing to search by: a blank title and no ISBN. An ISBN, when the
/// book has one, is the whole search; otherwise the title and the first author.
pub(crate) fn url(query: &BookQuery) -> Option<String> {
    if text::blank(&query.title) && query.isbn.is_none() {
        return None;
    }
    let mut url = String::from(SEARCH);
    match &query.isbn {
        Some(isbn) => push(&mut url, "isbn", isbn),
        None => {
            push(&mut url, "title", &query.title);
            if let Some(author) = query.authors.first() {
                push(&mut url, "author", author);
            }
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

/// Java's `URLEncoder.encode(value, UTF_8)`: letters, digits and `.-*_` as they are, a space as `+`, and every other
/// byte of the UTF-8 as `%XX` in capitals.
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The storage key of a search's cached answer: `search:` and the URL's SHA-256 in lowercase hex.
pub(crate) fn cache_key(url: &str) -> String {
    format!("search:{}", sha256::hex(url.as_bytes()))
}

/// The cached value Kotlin writes: `{"at":<epoch seconds>,"body":<the answer as a JSON string>}`.
pub(crate) fn cache_value(at: i64, body: &str) -> String {
    let body = serde_json::to_string(body).unwrap_or_default();
    format!(r#"{{"at":{at},"body":{body}}}"#)
}

/// The candidates for `query`: from the cache while it is under 30 days old, otherwise from openlibrary.org. An answer
/// other than 200 is logged and finds nothing; an answer that isn't the JSON expected fails the call and is not kept.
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
    // Read before keeping: Kotlin kept the answer first, so one that wasn't JSON failed every lookup for 30 days.
    let candidates = parse_search(&answer.body)?;
    storage::put(&key, &cache_value(now, &answer.body))?;
    Ok(candidates)
}

/// The cached answer's candidates while it is fresh. A row that can't be read, or whose answer isn't the JSON
/// expected (Kotlin could keep one), counts as no row, so the search is sent again and the row replaced.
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

/// One doc of a search answer, read as Kotlin's `Json { ignoreUnknownKeys = true }` reads it: unknown fields are
/// skipped, a missing list is empty, and a `null` where a list belongs is refused.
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

/// An `Int?` as kotlinx.serialization reads one: `null`, a whole number that fits, or such a number in quotes.
fn int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    let number = match Value::deserialize(deserializer)? {
        Value::Null => return Ok(None),
        Value::Number(number) => number.as_i64(),
        Value::String(quoted) => {
            let digits = quoted.strip_prefix('-').unwrap_or(&quoted);
            let whole = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            whole.then(|| quoted.parse::<i64>().ok()).flatten()
        }
        _ => None,
    };
    number
        .and_then(|n| i32::try_from(n).ok())
        .map(Some)
        .ok_or_else(|| D::Error::custom("expected a whole number"))
}

/// Kotlin's `parseSearch`: each doc with a key, its subjects up to 40 characters, without repeats and at most 12, its
/// first 13-character ISBN and its link.
pub(crate) fn parse_search(body: &str) -> Result<Vec<MetadataCandidate>, String> {
    let refused =
        |reason: &dyn std::fmt::Display| format!("openlibrary.org's answer isn't the JSON expected: {reason}");
    // Kotlin reads only objects as records; serde would also take an array, so each level is checked first.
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

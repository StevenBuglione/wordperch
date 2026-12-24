use crate::catalog::{Obj, Pagination, id};
use crate::{CONTRACT, ContentReceipt, CoverImage, Failure, wordperch::plugin::library_upstream};
use base64::Engine as _;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub(crate) fn send<T: DeserializeOwned>(op: &str, path: &str, body: Option<Value>) -> Result<T, Failure> {
    let mut query = serde_json::Map::new();
    query.insert("path".to_owned(), Value::String(format!("api/{path}")));
    if let Some(value) = body {
        query.insert("body".to_owned(), value);
    }
    request(op, &Value::Object(query))
}
fn request<T: DeserializeOwned>(op: &str, query: &Value) -> Result<T, Failure> {
    let answer = library_upstream::upstream(op, &query.to_string())?;
    serde_json::from_str(&answer).map_err(|_| CONTRACT.into())
}

pub(crate) fn get<T: DeserializeOwned>(path: &str) -> Result<T, Failure> {
    send("get", path, None)
}

#[derive(Deserialize)]
struct Reply<T> {
    data: Vec<Obj<T>>,
    pagination: Option<Obj<Pagination>>,
}
pub(crate) fn page_request<T: DeserializeOwned>(
    page: i32,
    size: i32,
    body: Value,
) -> Result<(Vec<Obj<T>>, Option<Pagination>), Failure> {
    if page < 1 || size < 1 {
        return Err(CONTRACT.into());
    }
    let reply: Reply<T> = send(
        "query",
        &format!("Series/v2?PageNumber={page}&PageSize={size}"),
        Some(body),
    )?;
    Ok((reply.data, reply.pagination.map(|o| o.0)))
}

pub(crate) fn encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            if write!(out, "%{byte:02X}").is_err() {
                return String::new();
            }
        }
    }
    out
}

#[derive(Deserialize)]
struct Image {
    mime: String,
    data: String,
}
pub(crate) fn cover(series: &str, book: Option<&str>) -> Result<CoverImage, Failure> {
    let path = match book {
        Some(b) => format!("Image/chapter-cover?chapterId={}", id(b)?),
        None => format!("Image/series-cover?seriesId={}", id(series)?),
    };
    image(&path)
}

pub(crate) fn portrait(person: &str) -> Result<CoverImage, Failure> {
    image(&format!("Image/person-cover?personId={}", id(person)?))
}

fn image(path: &str) -> Result<CoverImage, Failure> {
    let img: Image = send("image", path, None).map_err(|e| {
        if e == "upstream_access_denied" {
            "upstream_not_found".to_owned()
        } else {
            e
        }
    })?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(img.data)
        .map_err(|_| CONTRACT)?;
    if bytes.is_empty() {
        return Err("upstream_not_found".into());
    }
    Ok(CoverImage { type_: img.mime, bytes })
}

#[derive(Deserialize)]
struct Receipt {
    size: i64,
    sha256: String,
    declared: Option<i64>,
}
pub(crate) fn content(book: &str, limit: i64) -> Result<ContentReceipt, Failure> {
    let path = format!("api/Download/chapter?chapterId={}", id(book)?);
    let receipt: Receipt = request("download", &json!({"path":path,"book":book})).map_err(|e| match e.as_str() {
        "upstream_access_denied" => "download_denied".into(),
        "upstream_not_found" => "book_not_found".into(),
        _ => e,
    })?;
    if receipt.size > limit {
        return Err("epub_size_limit".into());
    }
    Ok(ContentReceipt {
        bytes: receipt.size,
        sha256: receipt.sha256,
        declared_bytes: receipt.declared,
    })
}

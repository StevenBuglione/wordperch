use base64::Engine as _;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::Key;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::Reader;
use crate::Services;

pub(in crate::api) const MAX_CURSOR: usize = 1024;

pub(super) const MAX_ID: usize = 256 + 19;

const MAX_PAGE: i64 = 1_000_000;

pub(super) const CURSOR_SECONDS: i64 = 15 * 60;

#[derive(Debug, Clone)]
pub(super) struct Cursor {
    pub(super) page: i64,
    pub(super) total: i64,
    pub(super) after: Option<Vec<Key>>,
    pub(super) by_letter: bool,
}

pub(super) fn context(reader: &Reader, scope: &str) -> Vec<u8> {
    let session = if reader.grant.display || reader.grant.key {
        "display".to_owned()
    } else if reader.scheduled {
        "app".to_owned()
    } else {
        reader.grant.digest.iter().fold(String::new(), |mut hex, b| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{b:02x}");
            hex
        })
    };
    format!("catalog/{}/{}/{session}/{scope}", reader.connection, reader.grant.id).into_bytes()
}

pub(super) fn key_json(key: &Key) -> Value {
    match key {
        Key::Int(n) => json!(n),
        Key::Real(n) => json!(n),
        Key::Text(t) => json!(t),
    }
}

pub(super) fn encode<S: Services>(api: &Api<S>, reader: &Reader, scope: &str, cursor: &Cursor) -> Result<String, Stop> {
    let aead = api.aead().ok_or_else(super::super::served::unavailable)?;
    let mut body = serde_json::Map::new();
    body.insert("p".into(), json!(cursor.page));
    body.insert("t".into(), json!(cursor.total));
    if let Some(after) = &cursor.after {
        body.insert("k".into(), Value::Array(after.iter().map(key_json).collect()));
    }
    if cursor.by_letter {
        body.insert("l".into(), json!(true));
    }
    let plain = format!("{}:{}", now() + CURSOR_SECONDS, Value::Object(body));
    let sealed = aead
        .encrypt(plain.as_bytes(), &context(reader, scope))
        .map_err(|_| Stop::Fail(Error::Internal("a cursor could not be sealed")))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sealed))
}

pub(super) fn decode<S: Services>(api: &Api<S>, reader: &Reader, scope: &str, value: &str) -> Result<Cursor, Stop> {
    let invalid = || Stop::Fail(Error::Failure("invalid_catalog_cursor"));
    let shaped = (24..=MAX_CURSOR).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !shaped {
        return Err(invalid());
    }
    let aead = api.aead().ok_or_else(super::super::served::unavailable)?;
    let sealed = url_decoder().decode(value).map_err(|_| invalid())?;
    let plain = aead.decrypt(&sealed, &context(reader, scope)).map_err(|_| invalid())?;
    let text = String::from_utf8_lossy(&plain);
    let (deadline, body) = text.split_once(':').ok_or_else(invalid)?;
    if int_long(deadline).is_none_or(|d| d <= now()) {
        return Err(invalid());
    }
    let body: Value = serde_json::from_str(body).map_err(|_| invalid())?;
    let page = body.get("p").and_then(Value::as_i64).ok_or_else(invalid)?;
    if !(2..=MAX_PAGE).contains(&page) {
        return Err(invalid());
    }
    let total = body.get("t").and_then(Value::as_i64).ok_or_else(invalid)?;
    let after = match body.get("k") {
        Some(Value::Array(keys)) => Some(
            keys.iter()
                .map(|k| match k {
                    Value::String(s) => Some(Key::Text(s.clone())),
                    Value::Number(n) => n.as_i64().map(Key::Int).or_else(|| n.as_f64().map(Key::Real)),
                    Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(invalid)?,
        ),
        _ => None,
    };
    Ok(Cursor {
        page,
        total,
        after,
        by_letter: body.get("l").and_then(Value::as_bool).unwrap_or(false),
    })
}

pub(super) fn url_decoder() -> base64::engine::GeneralPurpose {
    base64::engine::GeneralPurpose::new(
        &base64::alphabet::URL_SAFE,
        base64::engine::GeneralPurposeConfig::new()
            .with_encode_padding(false)
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    )
}

pub(super) fn int_long(text: &str) -> Option<i64> {
    utf16::to_long(text)
}

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use wordperch_core::language::Language;
use wordperch_crypto::tokens::API_KEY_PREFIX;
use wordperch_library_api::offline::PLUGIN_OFF;
use wordperch_store::Error;

use super::failure::failure_status;

pub(crate) fn private(headers: &mut HeaderMap) {
    headers.append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.append(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
}

pub(crate) fn json<T: Serialize>(status: StatusCode, value: &T) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => {
            let mut response = (status, Body::from(body)).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
            response
        }
        Err(error) => internal(&error.to_string()),
    }
}

pub(crate) fn private_json<T: Serialize>(status: StatusCode, value: &T) -> Response {
    let mut response = json(status, value);
    private(response.headers_mut());
    response
}

#[derive(Debug, Clone)]
pub(crate) struct Refused(pub(crate) String);

pub(crate) fn error(status: StatusCode, code: &str) -> Response {
    let mut response = private_json(status, &serde_json::json!({ "code": code }));
    response.extensions_mut().insert(Refused(code.to_owned()));
    response
}

pub(crate) fn library_failure(code: &'static str) -> Response {
    let status = match code {
        "upstream_key_rejected" | "upstream_credentials_rejected" => StatusCode::UNAUTHORIZED,
        "upstream_access_denied" => StatusCode::FORBIDDEN,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    };
    if code == PLUGIN_OFF {
        return private_json(
            status,
            &serde_json::json!({ "code": "upstream_unavailable", "because": code }),
        );
    }
    error(status, code)
}

pub(crate) fn cookie_first(mut reply: Response, cookie: &Cookie<'_>) -> Response {
    reply.headers_mut().insert(header::SET_COOKIE, cookie.header());
    let headers = std::mem::take(reply.headers_mut());
    let order = [
        header::SET_COOKIE,
        header::CACHE_CONTROL,
        header::X_CONTENT_TYPE_OPTIONS,
        header::CONTENT_TYPE,
    ];
    for name in order {
        for value in headers.get_all(&name) {
            reply.headers_mut().append(name.clone(), value.clone());
        }
    }
    reply
}

pub(crate) fn internal(message: &str) -> Response {
    let mut response = (StatusCode::INTERNAL_SERVER_ERROR, Body::from(message.to_owned())).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    response
}

pub(crate) fn failure(error: &Error) -> Response {
    match error {
        Error::Failure(code) => {
            let status = failure_status(code)
                .and_then(|s| StatusCode::from_u16(s).ok())
                .unwrap_or(StatusCode::UNAUTHORIZED);
            self::error(status, code)
        }
        Error::Store(store) => {
            tracing::warn!(error = %store, "the database failed");
            self::error(StatusCode::SERVICE_UNAVAILABLE, "storage_unavailable")
        }
        Error::Random(message) | Error::Unhandled(message) => internal(message),
        Error::Internal(message) => internal(message),
    }
}

pub(crate) fn failure_after_private(error: &Error) -> Response {
    let mut response = failure(error);
    private(response.headers_mut());
    response
}

pub(crate) fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
}

pub(crate) async fn body(request: Request, maximum: usize) -> Result<Vec<u8>, Response> {
    if !is_json(request.headers()) {
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_json"));
    }
    match to_bytes(request.into_body(), maximum + 1).await {
        Ok(bytes) if bytes.len() <= maximum => Ok(bytes.to_vec()),
        _ => Err(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")),
    }
}

pub(crate) fn text(bytes: &[u8]) -> Result<&str, Response> {
    wordperch_core::java::utf8::strict(bytes).map_err(|length| internal(&format!("Input length = {length}")))
}

pub(crate) struct Cookie<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub max_age: i64,
    pub expires_epoch: bool,
    pub path: &'a str,
    pub secure: bool,
    pub same_site: &'a str,
}

impl Cookie<'_> {
    pub(crate) fn header(&self) -> HeaderValue {
        let mut text = format!("{}={}; Max-Age={}", self.name, self.value, self.max_age);
        if self.expires_epoch {
            text.push_str("; Expires=Thu, 01 Jan 1970 00:00:00 GMT");
        }
        text.push_str("; Path=");
        text.push_str(self.path);
        if self.secure {
            text.push_str("; Secure");
        }
        text.push_str("; HttpOnly; SameSite=");
        text.push_str(self.same_site);
        text.push_str("; $x-enc=URI_ENCODING");
        HeaderValue::from_str(&text).unwrap_or_else(|_| HeaderValue::from_static(""))
    }
}

pub(crate) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.trim_matches('"'))
        .filter(|value| !value.starts_with(API_KEY_PREFIX))
}

pub(crate) fn malformed_escape(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.iter().enumerate().any(|(at, &b)| {
        b == b'%'
            && !bytes
                .get(at + 1..at + 3)
                .is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit))
    })
}

pub(crate) fn header(headers: &HeaderMap, name: impl header::AsHeaderName) -> Option<String> {
    headers
        .get(name)
        .map(|v| v.as_bytes().iter().map(|&b| char::from(b)).collect())
}

pub(crate) fn language(parts: &Parts) -> Language {
    asked_language(parts).unwrap_or_default()
}

pub(crate) fn language_in(headers: &HeaderMap) -> Language {
    asked_in(headers).unwrap_or_default()
}

pub(crate) fn asked_language(parts: &Parts) -> Option<Language> {
    asked_in(&parts.headers)
}

fn asked_in(headers: &HeaderMap) -> Option<Language> {
    let asked = header(headers, header::ACCEPT_LANGUAGE)?;
    let first = asked.split([',', ';', '-']).next().map(str::trim);
    Some(Language::of(first))
}

pub(crate) fn query(uri: &axum::http::Uri, name: &str) -> Option<String> {
    crate::query::Query::of(uri).ok()?.get(name).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_malformed_escape_is_found() {
        for malformed in ["/a%ZZ", "/%", "/a%2"] {
            assert!(malformed_escape(malformed), "{malformed}");
        }
        for read in ["", "/a+b", "/%C3%A9", "/%C3"] {
            assert!(!malformed_escape(read), "{read}");
        }
    }

    #[test]
    fn cookies_are_written_in_order() {
        let set = Cookie {
            name: "wordperch-reader",
            value: "abc",
            max_age: 34_560_000,
            expires_epoch: false,
            path: "/",
            secure: false,
            same_site: "Strict",
        };
        assert_eq!(
            set.header(),
            "wordperch-reader=abc; Max-Age=34560000; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING"
        );
        let clear = Cookie {
            value: "",
            max_age: 0,
            expires_epoch: true,
            ..set
        };
        assert_eq!(
            clear.header(),
            "wordperch-reader=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING"
        );
    }

    #[test]
    fn reads_cookies_and_queries() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("a=1; wordperch-owner=xyz; wordperch-owner=later"),
        );
        assert_eq!(cookie(&headers, "wordperch-owner"), Some("xyz"));
        let uri: axum::http::Uri = "/x?displayMajor=1&b=%20c".parse().unwrap();
        assert_eq!(query(&uri, "displayMajor").as_deref(), Some("1"));
        assert_eq!(query(&uri, "b").as_deref(), Some(" c"));
    }
}

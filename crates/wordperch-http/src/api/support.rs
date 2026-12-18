//! Request and reply conventions shared by every route, as Kotlin's `http/HttpSupport.kt` and `StatusPages`
//! apply them.

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use wordperch_accounts::Error;

use super::failure::failure_status;

/// `Cache-Control: no-store` and `nosniff`, which Kotlin's `privateResponse()` adds. Adding them twice is deliberate
/// where Kotlin does too: it appends the headers, so a reply that was made private before a failure carries them twice.
pub(crate) fn private(headers: &mut HeaderMap) {
    headers.append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.append(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
}

/// A JSON reply as Ktor's `respond` writes one: `application/json`, no charset.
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

/// A private JSON reply.
pub(crate) fn private_json<T: Serialize>(status: StatusCode, value: &T) -> Response {
    let mut response = json(status, value);
    private(response.headers_mut());
    response
}

/// Kotlin's `call.error(status, code)`: private, with `{"code": …}`.
pub(crate) fn error(status: StatusCode, code: &str) -> Response {
    private_json(status, &serde_json::json!({ "code": code }))
}

/// Kotlin's `LibraryFailure` handler: the provider refused the key or credentials (401), access (403), or anything
/// else went wrong upstream (503).
pub(crate) fn library_failure(code: &'static str) -> Response {
    let status = match code {
        "upstream_key_rejected" | "upstream_credentials_rejected" => StatusCode::UNAUTHORIZED,
        "upstream_access_denied" => StatusCode::FORBIDDEN,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    };
    error(status, code)
}

/// `reply` with `cookie` set first, as Ktor writes a cookie appended before the private headers.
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

/// An unhandled exception in Kotlin: 500 with its message as plain text.
pub(crate) fn internal(message: &str) -> Response {
    let mut response = (StatusCode::INTERNAL_SERVER_ERROR, Body::from(message.to_owned())).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=UTF-8"),
    );
    response
}

/// How Kotlin's `StatusPages` answers an exception from a route.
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

/// Adds the private headers a route set before it failed, as Kotlin's appended headers stay on the failure reply.
pub(crate) fn failure_after_private(error: &Error) -> Response {
    let mut response = failure(error);
    private(response.headers_mut());
    response
}

/// Whether the request's `Content-Type` is `application/json`, parameters allowed (Ktor's `match`).
pub(crate) fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
}

/// A request body as Kotlin's `sourceRequest` reads it: JSON only, at most `maximum` bytes, UTF-8, strict.
/// `Err` is the reply Kotlin gives; `Ok(None)` is a body that didn't parse when the route turns that into `null`.
pub(crate) async fn body(request: Request, maximum: usize) -> Result<Vec<u8>, Response> {
    if !is_json(request.headers()) {
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "expected_json"));
    }
    match to_bytes(request.into_body(), maximum + 1).await {
        Ok(bytes) if bytes.len() <= maximum => Ok(bytes.to_vec()),
        _ => Err(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")),
    }
}

/// UTF-8 text as Kotlin's `decodeToString(throwOnInvalidSequence = true)` reads it; invalid input fails the request
/// with Java's `MalformedInputException` message.
pub(crate) fn text(bytes: &[u8]) -> Result<&str, Response> {
    std::str::from_utf8(bytes).map_err(|e| internal(&format!("Input length = {}", e.error_len().unwrap_or(1))))
}

/// A cookie as Ktor 3 writes it.
pub(crate) struct Cookie<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub max_age: i64,
    /// A cleared cookie also carries `Expires` at the epoch when Kotlin sets it.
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

/// A request cookie's value, as Ktor's `request.cookies[name]` reads it: the first one of that name.
pub(crate) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.trim_matches('"'))
}

/// Whether Rust leaves a request with this query to Kotlin: an escape that isn't `%` and two hex digits, which Ktor
/// refuses when a route reads the query ("Unable to decode query parameters", 400), or escapes that aren't UTF-8,
/// which Ktor decodes its own way (`%C3` is a replacement character).
pub(crate) fn undecodable(query: &str) -> bool {
    malformed_escape(query) || percent_encoding::percent_decode_str(query).decode_utf8().is_err()
}

/// Whether `text` has a `%` not followed by two hex digits. In a path Ktor refuses it before routing ("Url decode
/// failed for …", 400), whatever the route.
pub(crate) fn malformed_escape(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.iter().enumerate().any(|(at, &b)| {
        b == b'%'
            && !bytes
                .get(at + 1..at + 3)
                .is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit))
    })
}

/// The first value of a query parameter, percent-decoded.
pub(crate) fn query<'a>(uri: &'a axum::http::Uri, name: &str) -> Option<std::borrow::Cow<'a, str>> {
    uri.query()?
        .split('&')
        .filter_map(|pair| pair.split_once('=').or(Some((pair, ""))))
        .find_map(|(key, value)| {
            (percent_encoding::percent_decode_str(key).decode_utf8().ok()? == name)
                .then(|| {
                    percent_encoding::percent_decode_str(&value.replace('+', " "))
                        .decode_utf8()
                        .ok()
                        .map(|v| std::borrow::Cow::Owned(v.into_owned()))
                })
                .flatten()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_malformed_escape_or_bytes_that_are_not_utf8_go_to_kotlin() {
        for refused in ["q=%ZZ", "q=%", "q=a%2", "q=%C3", "%zz=1"] {
            assert!(undecodable(refused), "{refused}");
        }
        for read in ["", "q=a+b", "q=%C3%A9", "q=%2f%2F", "a=1&b=%20"] {
            assert!(!undecodable(read), "{read}");
        }
    }

    #[test]
    fn cookies_look_like_ktor() {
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

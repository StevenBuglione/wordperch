use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue};
use axum::response::Response;
use wordperch_core::reading::checkpoint::Reading;

use super::support::header;

const BEGAN: HeaderName = HeaderName::from_static("wordperch-reading-began");
const BEGINS: HeaderName = HeaderName::from_static("wordperch-new-reading");
const FINISHED: HeaderName = HeaderName::from_static("wordperch-finished-at");

pub(super) fn asked(parts: &Parts) -> Reading {
    Reading {
        known: header(&parts.headers, BEGAN)
            .and_then(|known| known.parse().ok())
            .filter(|known| *known >= 0),
        begins: header(&parts.headers, BEGINS).as_deref() == Some("true"),
    }
}

pub(super) fn told(mut reply: Response, began: i32) -> Response {
    reply.headers_mut().insert(BEGAN, HeaderValue::from(began));
    reply
}

pub(super) fn finished_at(parts: &Parts) -> Option<i64> {
    header(&parts.headers, FINISHED)?.parse().ok()
}

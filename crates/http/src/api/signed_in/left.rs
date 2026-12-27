use axum::http::HeaderMap;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use super::{Told, verifier};

const LEFT: &str = "x-wordperch-left";

pub(super) fn of(headers: &HeaderMap) -> Option<[u8; 32]> {
    let mark = headers.get(LEFT)?.to_str().ok()?;
    URL_SAFE_NO_PAD.decode(mark).ok()?.try_into().ok()
}

pub(super) fn replaced(told: &Told) -> Vec<[u8; 32]> {
    let here = told.reader.as_deref().map(verifier);
    here.into_iter().chain(told.left).collect()
}

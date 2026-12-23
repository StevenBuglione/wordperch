use axum::body::Body;
use axum::http::{StatusCode, header};
use axum::response::Response;

fn answer(status: StatusCode, body: impl Into<Body>) -> Response {
    let mut response = Response::new(body.into());
    *response.status_mut() = status;
    response
}

pub(super) fn xml(body: &str) -> Response {
    answer(
        StatusCode::OK,
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}"),
    )
}

pub(super) fn refusal(status: StatusCode, code: &str) -> Response {
    answer(
        status,
        format!("<Error><Code>{code}</Code><Message>Synthetic.</Message></Error>"),
    )
}

pub(super) fn tagged(tag: &str) -> Response {
    let mut response = answer(StatusCode::OK, Body::empty());
    if let Ok(tag) = format!("\"{tag}\"").parse() {
        response.headers_mut().insert(header::ETAG, tag);
    }
    response
}

pub(super) fn bytes(bytes: Vec<u8>, ranged: bool) -> Response {
    let status = if ranged {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    answer(status, bytes)
}

pub(super) fn empty() -> Response {
    answer(StatusCode::NO_CONTENT, Body::empty())
}

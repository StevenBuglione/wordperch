use axum::body::Body;
use axum::http::{Method, Request, header};
use axum::response::Response;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use wordperch_contract::types::NotePageChanged;

use super::super::super::ai::space::tests::world::{ORIGIN, World, cookie_of};
use super::super::{route, serve};

pub(super) const PAGES: &str = "me/notebook/pages";

pub(super) fn words(id: &str, text: &str) -> Value {
    json!({"id": id, "kind": "paragraph", "text": text})
}

pub(super) fn page(id: &str, book: Option<&str>, blocks: &[Value]) -> Value {
    let mut page =
        json!({"operationId": format!("make-{id}"), "id": id, "title": format!("About {id}"), "blocks": blocks});
    if let Some(book) = book {
        page["book"] = book.into();
    }
    page
}

pub(super) fn rewrite(operation: &str, block: &str, text: &str) -> Value {
    json!({"operationId": operation, "revision": 1, "operations": [
        {"type": "change", "block": block, "text": text}]})
}

pub(super) async fn answer(world: &World, who: &str, method: Method, path: &str, body: Option<&Value>) -> Response {
    let local = path.split('?').next().unwrap();
    let request = Request::builder()
        .method(method.clone())
        .uri(format!("/api/v2/{path}"))
        .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(who)))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let route = route(&method, local).unwrap_or_else(|| panic!("no route for {path}"));
    Box::pin(serve(&world.api, request, route)).await.unwrap()
}

pub(in crate::api) async fn send(
    world: &World,
    who: &str,
    method: Method,
    path: &str,
    body: Option<&Value>,
) -> (u16, Value) {
    let reply = answer(world, who, method, path, body).await;
    let status = reply.status().as_u16();
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

pub(in crate::api) async fn get<T: DeserializeOwned>(world: &World, who: &str, path: &str) -> T {
    let (status, body) = send(world, who, Method::GET, path, None).await;
    assert_eq!(status, 200, "{path}: {body}");
    serde_json::from_value(body).unwrap()
}

pub(super) async fn post(world: &World, who: &str, path: &str, body: &Value) -> NotePageChanged {
    let (status, body) = send(world, who, Method::POST, path, Some(body)).await;
    assert!([200, 201].contains(&status), "{path}: {status} {body}");
    serde_json::from_value(body).unwrap()
}

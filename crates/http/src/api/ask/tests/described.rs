use axum::body::Body;
use axum::http::{Method, Request, header};
use serde_json::{Value, json};

use super::super::super::ai::space::tests::script::Step;
use super::super::super::ai::space::tests::world::{ANN, BOOK, ORIGIN, World, cookie_of};
use super::super::{route, serve};

const OPERATION: &str = "5a0c4a4e-0a53-4a7e-9c0e-0f6e6a2f7b11";

const READ: &str = "Mara carried the lantern along the quay.\n\n\
“The rope will hold,” said Mara.\n\n\
The rain fell all night on the empty road.\n\n\
“Go home and sleep,” Mara said.";

fn reading() -> World {
    let world = World::new();
    let later = "Mara lost the lantern to Corvane.";
    world.edition("e1b", BOOK, &[("one", READ.into()), ("two", later.into())]);
    let end = i32::try_from(READ.encode_utf16().count()).unwrap();
    world.read(ANN, "e1b", "one", end);
    world
}

fn told(description: &str, facts: &[&str], passages: &[i64]) -> Value {
    let citations: Vec<Value> = passages
        .iter()
        .map(|passage| json!({"passage": passage, "label": "What she does for a living"}))
        .collect();
    json!({"name": "Mara", "role": "", "description": description, "facts": facts, "citations": citations})
}

async fn send(world: &World, method: Method, query: &str, body: Option<&Value>) -> (u16, Value) {
    let local = format!("books/{BOOK}/xray/person");
    let request = Request::builder()
        .method(method.clone())
        .uri(format!("/api/v2/{local}{query}"))
        .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(ANN)))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let route = route(&method, &local).unwrap();
    let reply = Box::pin(serve(&world.api, request, route)).await.unwrap();
    let status = reply.status().as_u16();
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn described(world: &World, told: Value) -> (u16, Value) {
    let (status, person) = send(world, Method::GET, "?name=Mara", None).await;
    assert_eq!((status, &person["about"]), (200, &Value::Null), "{person}");
    assert_ne!(person["moments"], json!([]), "{person}");
    world.script.steps.lock().unwrap().push_back(Step::Fill(told));
    let body = json!({"name": "Mara", "offer": person["offer"], "operationId": OPERATION});
    send(world, Method::POST, "", Some(&body)).await
}

#[tokio::test]
async fn a_description_comes_with_a_passage_already_read() {
    let world = reading();
    let (status, body) = described(
        &world,
        told("Mara carries the lantern.", &["She walks along the quay"], &[0]),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let about = &body["about"];
    assert_eq!(about["because"], "Mara carries the lantern.");
    assert_eq!(about["facts"], json!(["She walks along the quay"]));
    let moments = about["moments"].as_array().unwrap();
    assert_eq!((moments.len(), &moments[0]["href"]), (1, &json!("one")), "{about}");
    assert!(moments[0]["quote"].as_str().unwrap().contains("Mara"), "{about}");
}

#[tokio::test]
async fn a_description_without_a_passage_is_not_shown() {
    for passages in [&[][..], &[40][..]] {
        let world = reading();
        let (status, body) = described(&world, told("Mara carries the lantern.", &[], passages)).await;
        assert_ne!(status, 200, "{passages:?} {body}");
        assert_eq!(body["code"], "ai_answer_empty", "{passages:?} {body}");
    }
}

#[tokio::test]
async fn a_line_from_beyond_the_readers_place_is_left_out() {
    let world = reading();
    let ahead = "Mara loses the lantern to Corvane.";
    let (status, body) = described(
        &world,
        told(ahead, &["She walks along the quay", "She is 947 years old"], &[0]),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["about"]["because"], Value::Null);
    assert_eq!(body["about"]["facts"], json!(["She walks along the quay"]));

    let world = reading();
    let (_, body) = described(&world, told(ahead, &[], &[0])).await;
    assert_eq!(body["code"], "ai_answer_empty", "{body}");
}

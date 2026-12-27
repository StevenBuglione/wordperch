use axum::http::Method;
use serde_json::{Value, json};

use super::super::space::tests::world::{ANN, BOOK, OTHER_BOOK, World};

mod answers;
mod places;
mod shelves;

const ROAD: &str = "Wonders who built the stone road.";

async fn made(world: &World, reader: &str, body: Value) -> (u16, Value) {
    world.send(reader, Method::POST, "me/ai/projects", Some(&body)).await
}

async fn project(world: &World, books: &[&str]) -> String {
    let (status, made) = made(world, ANN, json!({"name": "Rivers and lights", "books": books})).await;
    assert_eq!(status, 200, "{made}");
    made["id"].as_str().unwrap().to_owned()
}

async fn both(world: &World) -> String {
    world.read(ANN, "e1", "one", 900);
    world.read(ANN, "e2", "one", 900);
    project(world, &[BOOK, OTHER_BOOK]).await
}

async fn page(world: &World, project: &str) -> Value {
    world.get(ANN, &format!("me/ai/projects/{project}/space")).await
}

async fn change(world: &World, project: &str, body: Value) -> (u16, Value) {
    let path = format!("me/ai/projects/{project}");
    world.send(ANN, Method::PATCH, &path, Some(&body)).await
}

async fn delete(world: &World, project: &str, chats: &str) -> u16 {
    let path = format!("me/ai/projects/{project}{chats}");
    world.send(ANN, Method::DELETE, &path, None).await.0
}

async fn chat_in(world: &World, project: &str, book: Option<&str>) -> String {
    let body = json!({"mode": "ask", "book": book, "project": project});
    let (status, made) = world.send(ANN, Method::POST, "me/ai/threads", Some(&body)).await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(made["project"], project, "{made}");
    made["id"].as_str().unwrap().to_owned()
}

async fn moved(world: &World, thread: &str, project: &str) -> (u16, Value) {
    let path = format!("me/ai/threads/{thread}");
    let body = json!({"project": project});
    world.send(ANN, Method::PATCH, &path, Some(&body)).await
}

fn ids(chats: &Value) -> Vec<&str> {
    let chats = chats.as_array().unwrap().iter();
    chats.map(|chat| chat["id"].as_str().unwrap()).collect()
}

fn standings(page: &Value) -> Vec<(&str, &str)> {
    let books = page["project"]["books"].as_array().unwrap().iter();
    let told = books.map(|book| (book["id"].as_str().unwrap(), book["standing"].as_str().unwrap()));
    told.collect()
}

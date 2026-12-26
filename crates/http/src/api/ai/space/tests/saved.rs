use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;

use super::world::{ANN, BOB, BOOK, ORIGIN, World, cookie_of};
use crate::api::{ai_accounts, books};

const SAVED: [(&str, &str); 4] = [
    ("explained", "She wakes early.\n\n#explanation"),
    ("card", "Who walked past the stones?\n\nMara.\n\n#flashcard"),
    ("retold", "Mara leaves the shore.\n\n#recap"),
    ("thought", "Why does she go alone?\n\n#reflection"),
];
const QUOTE: &str = "Mara walked past the stones";

impl World {
    fn save_study(&self) {
        for (id, body) in SAVED {
            self.db
                .execute(
                    "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
                     VALUES(?,?,?,'e1','one',8,35,?,?,1,5,5)",
                    params![id, ANN, BOOK, QUOTE, body],
                )
                .unwrap();
        }
    }

    async fn sent_by(&self, cookie: &str, method: Method, local: &str) -> (u16, Value) {
        let request = Request::builder()
            .method(method.clone())
            .uri(format!("/api/v2/{local}"))
            .header(header::COOKIE, format!("wordperch-reader={cookie}"))
            .header(header::ORIGIN, ORIGIN)
            .body(Body::empty())
            .unwrap();
        let reply = if let Some(route) = ai_accounts::route(&method, local) {
            Box::pin(ai_accounts::serve(&self.api, request, route)).await.unwrap()
        } else {
            let route = books::route(&method, local).unwrap();
            Box::pin(books::serve(&self.api, request, route)).await.unwrap()
        };
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn saved(&self, cookie: &str) -> Vec<Value> {
        let (status, body) = self.sent_by(cookie, Method::GET, &format!("books/{BOOK}/notes")).await;
        assert_eq!(status, 200, "{body}");
        let mut notes = body["notes"].as_array().unwrap().clone();
        notes.sort_by_key(|note| note["id"].to_string());
        notes
    }
}

#[tokio::test]
async fn saved_study_keeps_its_passages_after_the_ai_leaves_and_on_a_new_device() {
    let world = World::new();
    world.save_study();
    let phone = cookie_of(ANN);
    let before = world.saved(&phone).await;
    assert_eq!(before.len(), SAVED.len());

    for account in ["small", "large", "strict"] {
        let (status, body) = world.sent_by(&phone, Method::DELETE, &format!("me/ai/{account}")).await;
        assert_eq!((status, &body["removed"]), (200, &json!(true)), "{body}");
    }
    assert_eq!(world.saved(&phone).await, before);

    let tablet = "C".repeat(43);
    world
        .db
        .execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,?,99999999999)",
            params![verifier(&tablet).as_slice(), ANN],
        )
        .unwrap();
    let there = world.saved(&tablet).await;
    assert_eq!(there, before);
    for note in &there {
        assert_eq!(
            (&note["href"], &note["start"], &note["quote"]),
            (&json!("one"), &json!(8), &json!(QUOTE)),
            "{note}"
        );
    }
    assert_eq!(world.saved(&cookie_of(BOB)).await, Vec::<Value>::new());
    assert_eq!(world.requests(), 0);
}

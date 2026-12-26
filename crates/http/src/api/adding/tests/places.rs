use axum::body::Body;
use axum::extract::Request;
use axum::http::header;
use serde_json::{Value, json};

use super::super::super::signed_in::tests::From;
use super::later::lamp;
use super::{Home, ORIGIN, text};

impl Home {
    async fn left_at(&self, who: &str, edition: &str, revision: i64, offset: i64) -> Value {
        let sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/editions/{edition}/progress"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, who)
            .header("WordPerch-Reader", self.id("bea"))
            .header("Idempotency-Key", format!("place-{edition}-{offset}"))
            .header(
                if revision == 0 {
                    header::IF_NONE_MATCH
                } else {
                    header::IF_MATCH
                },
                if revision == 0 {
                    "*".to_owned()
                } else {
                    format!("\"{revision}\"")
                },
            )
            .body(Body::from(json!({ "href": "one.xhtml", "offset": offset }).to_string()))
            .unwrap();
        let reply = self.house.send(sent).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    }
}

#[tokio::test]
async fn a_place_names_the_phone_it_was_read_on() {
    let home = Home::new().await;
    let item = home
        .alone(&home.bea, &lamp("The Iron Key", "Mara Quill", "2", "words"))
        .await;
    let edition = home.opens(&home.bea, text(&item["book"], "id")).await;
    let phone = home
        .house
        .sign_in("bea", From::App("phone", "Bea%E2%80%99s%20iPhone"), "")
        .await;
    assert_eq!(home.left_at(&phone, &edition, 0, 4).await["savedBy"], "Bea’s iPhone");
    let id = home.house.device_named(&phone, "Bea’s iPhone").await;
    let named = home
        .ask(&phone, "PUT", &format!("me/devices/{id}"), json!({ "name": "Bedside" }))
        .await;
    assert_eq!(named.status, 204, "{}", named.body);
    assert_eq!(home.left_at(&phone, &edition, 1, 9).await["savedBy"], "Bedside");
}

#[tokio::test]
async fn a_chat_names_the_book_and_not_its_series() {
    let home = Home::new().await;
    let item = home
        .alone(&home.bea, &lamp("The Iron Key", "Mara Quill", "2", "words"))
        .await;
    let asked = json!({ "mode": "ask", "book": item["book"]["id"], "title": "Whose key?" });
    let chat = home.ask(&home.bea, "POST", "me/ai/threads", asked).await;
    assert!(chat.status < 300, "{}", chat.body);
    assert_eq!(chat.body["bookTitle"], "The Iron Key");
}

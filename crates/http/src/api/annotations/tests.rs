use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use serde_json::{Value, json};

use crate::api::ai::space::tests::world::{ANN, BOOK, World};

const ID: &str = "00000000-0000-4000-8000-000000000078";

async fn asked(world: &World, method: &str, query: &str, body: Body) -> (u16, Value) {
    let sent = Request::builder()
        .method(method)
        .uri(format!("/api/v2/notes/{ID}{query}"))
        .header(header::COOKIE, format!("wordperch-reader={}", "A".repeat(43)))
        .header(header::ORIGIN, "https://books.test")
        .header(header::CONTENT_TYPE, "application/json");
    let reply = Box::pin(world.api.serve(sent.body(body).unwrap())).await.unwrap();
    let status = reply.status().as_u16();
    let bytes = to_bytes(reply.into_body(), 100_000).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

fn words(world: &World) -> Option<String> {
    world
        .db
        .query_row("SELECT body FROM reader_note WHERE id=?", [ID], |r| r.get(0))
        .ok()
}

#[tokio::test]
async fn a_note_changed_since_it_was_seen_is_not_deleted() {
    let world = World::new();
    world.read(ANN, "e1", "one", 900);
    world
        .db
        .execute(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,
                created_at,updated_at) VALUES(?1,?2,?3,'e1','one',1,18,'the lantern swung','The keeper signed both.',1,1,1)",
            rusqlite::params![ID, ANN, BOOK],
        )
        .unwrap();
    let edited = Body::from(json!({ "body": "My own words" }).to_string());
    assert_eq!(asked(&world, "PATCH", "", edited).await.0, 200);
    let (status, refusal) = asked(&world, "DELETE", "?expectedRevision=1", Body::empty()).await;
    assert_eq!((status, &refusal["code"]), (409, &json!("note_changed")));
    for unreadable in ["soon", "99999999999"] {
        let query = format!("?expectedRevision={unreadable}");
        let (status, refusal) = asked(&world, "DELETE", &query, Body::empty()).await;
        assert_eq!((status, &refusal["code"]), (422, &json!("invalid_note")));
    }
    assert_eq!(words(&world).as_deref(), Some("My own words"));
    assert_eq!(
        asked(&world, "DELETE", "?expectedRevision=2", Body::empty()).await.0,
        204
    );
    assert_eq!(words(&world), None);
}

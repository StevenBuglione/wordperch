use super::*;
use crate::api::helpers;

#[tokio::test]
async fn a_helper_runs_on_books_that_came_from_the_reader_alone() {
    let home = Home::new().await;
    let added = home.add(&home.ada, "The Lantern Road.epub", &lantern()).await;
    let asked = json!({ "example": "sunday-pick", "changes": [], "zone": "Europe/Madrid" });
    let preview = home.ask(&home.ada, "POST", "me/helpers/preview", asked).await.body;
    let kept = json!({
        "operationId": "00000000-0000-4000-8000-000000000001", "example": "sunday-pick", "changes": [],
        "fingerprint": preview["fingerprint"], "zone": "Europe/Madrid",
    });
    let page = home.ask(&home.ada, "POST", "me/helpers", kept).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let due: i64 = home
        .house
        .db
        .query_row("SELECT next_at FROM helper_due", [], |row| row.get(0))
        .unwrap();
    home.house.server.folders.clear();
    helpers::round(&home.house.server, due).await.unwrap();
    let own = format!("me/helpers/{}", text(&page.body, "id"));
    let page = home.get(&home.ada, &own).await;
    let picked = &page["card"]["books"][0];
    assert_eq!(picked["title"], "The Lantern Road", "{added} {page}");
    let told = home.get(&home.ada, "me/inbox?helpers=true").await;
    let mut told = told["items"].as_array().unwrap().iter();
    assert!(told.any(|item| item["kind"] == "helper"));
}

#[tokio::test]
async fn helpers_start_by_themselves_on_a_server_with_only_its_own_books() {
    let home = Home::new().await;
    let added = home.add(&home.ada, "The Lantern Road.epub", &lantern()).await;
    let asked = json!({ "example": "reading-diary", "changes": [], "zone": "Europe/Madrid" });
    let preview = home.ask(&home.ada, "POST", "me/helpers/preview", asked).await.body;
    let kept = json!({
        "operationId": "00000000-0000-4000-8000-000000000002", "example": "reading-diary", "changes": [],
        "fingerprint": preview["fingerprint"], "zone": "Europe/Madrid",
    });
    let page = home.ask(&home.ada, "POST", "me/helpers", kept).await;
    assert_eq!(page.status, 200, "{}", page.body);
    let marks = format!("me/books/{}/marks", text(&added["book"], "id"));
    let marked = home.ask(&home.ada, "PUT", &marks, json!({ "finished": true })).await;
    assert_eq!(marked.status, 200, "{}", marked.body);
    assert!(!home.house.server.serves_library().await, "no Kavita is connected");

    helpers::spawn(&home.house.server);
    let own = format!("me/helpers/{}", text(&page.body, "id"));
    let mut page = Value::Null;
    for _ in 0..200 {
        page = home.get(&home.ada, &own).await;
        if page["card"]["diary"]["page"].is_string() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let written = text(&page["card"]["diary"], "page");
    let written = home.get(&home.ada, &format!("me/notebook/pages/{written}")).await;
    assert_eq!(written["blocks"][0]["text"], "The Lantern Road", "{written}");
}

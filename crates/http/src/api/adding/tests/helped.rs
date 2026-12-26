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

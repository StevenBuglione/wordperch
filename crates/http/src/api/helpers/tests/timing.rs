use serde_json::{Value, json};
use wordperch_store::now;

use super::super::timer::round;
use super::{PATH, Shelves, ids};

impl Shelves {
    fn next(&self) -> i64 {
        let db = &self.stocked.linked.house.db;
        db.query_row("SELECT next_at FROM helper_due ORDER BY next_at LIMIT 1", [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    async fn at(&self, now: i64) {
        round(&self.stocked.linked.house.server, now).await.unwrap();
    }

    async fn messages(&self) -> Vec<Value> {
        let inbox = self.done("GET", "me/inbox?helpers=true", Value::Null).await;
        let all = inbox["items"].as_array().unwrap().iter();
        all.filter(|item| item["kind"] == "helper").cloned().collect()
    }
}

#[tokio::test]
async fn a_due_helper_runs_once_and_tells_its_reader() {
    let shelves = Shelves::new().await;
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let id = page["id"].as_str().unwrap();
    let promised = shelves.preview("sunday-pick", json!([])).await;
    let due = shelves.next();
    shelves.at(due - 1).await;
    assert_eq!(shelves.count("helper_run"), 0);
    shelves.at(due).await;
    shelves.at(due + 30).await;
    assert_eq!(shelves.count("helper_run"), 1);
    let page = shelves.done("GET", &format!("{PATH}/{id}"), Value::Null).await;
    assert_eq!(ids(&page["card"])[0], ids(&promised["card"])[0]);
    let told = shelves.messages().await;
    let older = shelves.done("GET", "me/inbox", Value::Null).await;
    assert_eq!(
        (&older["items"][0]["kind"], older["items"][0].get("helperId")),
        (&json!("admin"), None)
    );
    assert_eq!(told.len(), 1);
    assert_eq!(
        (&told[0]["helperId"], &told[0]["title"]),
        (&json!(id), &json!("Sunday pick"))
    );
    assert!(told[0]["body"].as_str().unwrap().starts_with("Tonight: "));
    shelves
        .done(
            "PUT",
            "me/preferences",
            json!({ "values": { "notify.helpers": "off" } }),
        )
        .await;
    assert_eq!(shelves.messages().await.len(), 0);
    assert!(shelves.next() > now());
}

#[tokio::test]
async fn a_reader_whose_library_is_away_is_tried_again_and_loses_nothing() {
    let shelves = Shelves::new().await;
    shelves.keep("sunday-pick", json!([]), 1).await;
    let due = shelves.next();
    shelves.stocked.run("DELETE FROM catalog_sync", []);
    shelves.at(due).await;
    assert_eq!(shelves.count("helper_run"), 0);
    shelves.at(due + 60).await;
    assert_eq!(shelves.count("helper_run"), 0);
}

#[tokio::test]
async fn a_server_that_was_off_for_weeks_runs_each_helper_at_most_once() {
    let shelves = Shelves::new().await;
    shelves.keep("sunday-pick", json!([]), 1).await;
    let late = shelves.next() + 40 * 86_400;
    shelves.at(late).await;
    shelves.at(late + 30).await;
    assert_eq!(shelves.count("helper_row"), 0);
    assert_eq!(shelves.count("helper_run WHERE ended='missed'"), 1);
    assert!(shelves.next() > late);
    assert_eq!(shelves.messages().await.len(), 0);
}

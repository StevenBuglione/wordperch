use serde_json::{Value, json};
use wordperch_store::now;

use super::super::timer::round;
use super::{PATH, Shelves, ids};

impl Shelves {
    pub(super) fn next(&self) -> i64 {
        let db = &self.stocked.linked.house.db;
        db.query_row("SELECT next_at FROM helper_due ORDER BY next_at LIMIT 1", [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    pub(super) async fn at(&self, now: i64) {
        round(&self.stocked.linked.house.server, now).await.unwrap();
    }

    pub(super) async fn messages(&self) -> Vec<Value> {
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
    assert_eq!(told.len(), 1);
    assert_eq!(
        (&told[0]["helperId"], &told[0]["title"]),
        (&json!(id), &json!("Sunday pick"))
    );
    assert!(told[0]["body"].as_str().unwrap().starts_with("Today: "));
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
async fn a_due_helper_tells_an_app_from_before_in_a_kind_it_knows() {
    let shelves = Shelves::new().await;
    shelves.keep("sunday-pick", json!([]), 1).await;
    shelves.at(shelves.next()).await;
    assert_eq!(shelves.messages().await.len(), 1);
    let older = shelves.done("GET", "me/inbox", Value::Null).await;
    let items = older["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!((&items[0]["kind"], items[0].get("helperId")), (&json!("admin"), None));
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

#[tokio::test]
async fn a_helper_that_fails_three_times_in_a_row_stops_and_says_so() {
    let shelves = Shelves::new().await;
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    let stocked = &shelves.stocked;
    stocked.run("CREATE TEMP TABLE good AS SELECT file FROM helper", []);
    for failed in 1..=3 {
        let due = shelves.next();
        stocked.run("UPDATE helper SET file='{}'", []);
        shelves.at(due).await;
        stocked.run("UPDATE helper SET file=(SELECT file FROM good)", []);
        assert_eq!(shelves.count("helper_run WHERE ended='failed'"), failed);
        let state = shelves.done("GET", &own, Value::Null).await["state"].take();
        assert_eq!(state, if failed < 3 { "on" } else { "stopped" });
    }
    assert_eq!(shelves.count("helper_due"), 0);
    let page = shelves.done("GET", &own, Value::Null).await;
    assert_eq!(page["stopped"], "It stopped: it didn’t work three times in a row.");
    let page = shelves.done("PATCH", &own, json!({ "on": true })).await;
    assert_eq!((&page["state"], page.get("stopped")), (&json!("on"), None));
    assert_eq!(shelves.count("helper_due"), 1);
}

#[tokio::test]
async fn a_helper_that_cannot_be_settled_holds_up_nobody_else() {
    let shelves = Shelves::new().await;
    shelves.keep("sunday-pick", json!([]), 1).await;
    shelves.keep("sunday-pick", json!([]), 2).await;
    let stocked = &shelves.stocked;
    stocked.run(
        "CREATE TRIGGER broken BEFORE INSERT ON helper_run
         WHEN new.helper_id=(SELECT min(id) FROM helper) BEGIN SELECT RAISE(ABORT, 'made up'); END",
        [],
    );
    let due = shelves.next();
    shelves.at(due).await;
    assert_eq!(shelves.count("helper_run"), 1);
    assert_eq!(shelves.next(), due);
    stocked.run("DROP TRIGGER broken", []);
    shelves.at(due + 60).await;
    assert_eq!(shelves.count("helper_run"), 1);
    shelves.at(due + 300).await;
    assert_eq!(shelves.count("helper_run"), 2);
}

#[tokio::test]
async fn an_open_page_hears_that_a_helper_ran() {
    let shelves = Shelves::new().await;
    shelves.keep("sunday-pick", json!([]), 1).await;
    let live = &shelves.stocked.linked.house.server.live;
    let (page, other) = (live.reader(&shelves.stocked.ada), live.reader("somebody-else"));
    let (known, theirs) = (live.mark(&page), live.mark(&other));
    let due = shelves.next();
    shelves.at(due - 1).await;
    assert_eq!(live.mark(&page), known);
    shelves.at(due).await;
    let heard = live.mark(&page);
    assert_ne!(heard, known);
    shelves.at(due + 30).await;
    assert_eq!((live.mark(&page), live.mark(&other)), (heard, theirs));
}

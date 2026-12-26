use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use super::linked::{LIBRARY, Linked};
use crate::api::catalog_sync;

async fn queued() -> Linked {
    let ada = Linked::new().await;
    let books = ada.house.call("GET", "books", &ada.cookie, Value::Null).await;
    assert_eq!(books.status, 200, "{}", books.body);
    assert_eq!(syncs(&ada), [("queued".to_owned(), None)]);
    ada
}

fn syncs(ada: &Linked) -> Vec<(String, Option<String>)> {
    ada.house
        .db
        .prepare("SELECT state, failure FROM server_job WHERE kind='catalog_sync'")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

async fn run(ada: &Linked) {
    let running = Arc::new(Mutex::new(HashSet::new()));
    catalog_sync::round(&ada.house.server, &running).await.unwrap();
    for _ in 0..200 {
        if running.lock().unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the sync did not end");
}

#[tokio::test]
async fn a_queued_sync_of_a_reader_the_library_signed_out_is_cancelled() {
    let ada = queued().await;
    let signed_out = ada
        .house
        .db
        .execute("DELETE FROM library_member_account WHERE connection_id=?", [LIBRARY])
        .unwrap();
    assert_eq!(signed_out, 1);
    run(&ada).await;
    assert_eq!(syncs(&ada), [("cancelled".to_owned(), None)]);
}

#[tokio::test]
async fn a_queued_sync_of_a_library_that_is_gone_from_its_address_still_fails() {
    let ada = queued().await;
    ada.house
        .db
        .execute(
            "UPDATE library_connection SET base_url='http://127.0.0.1:9' WHERE id=?",
            [LIBRARY],
        )
        .unwrap();
    run(&ada).await;
    assert_eq!(
        syncs(&ada),
        [("failed".to_owned(), Some("library_unreachable".to_owned()))]
    );
}

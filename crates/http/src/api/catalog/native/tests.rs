use std::sync::Arc;

use serde_json::Value;

use super::{Cache, arrived};
use crate::api::catalog::scheduled::tests::Shelves;
use crate::api::signed_in::tests::From;

const PHONE: From<'static> = From::App("phone", "Phone");
fn arrive(shelves: &Shelves, books: usize) {
    let store = shelves.house.server.store().unwrap();
    store
        .write(|tx| {
            for n in 0..books {
                tx.execute(
                    "INSERT INTO folder_entry(id,connection_id,path,stamp,digest,metadata,added_at,changed_at)
                     SELECT ?1,connection_id,?1,stamp,?1,json_set(metadata,'$.title',?2),added_at,changed_at
                     FROM folder_entry WHERE path='book.epub'",
                    (format!("{n:032x}"), format!("Harbour {n}")),
                )?;
            }
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
}

async fn listed(shelves: &Shelves, who: &str) -> Value {
    let reply = shelves
        .house
        .call("GET", "books?query=ellison&sort=title", who, Value::Null)
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["total"].clone()
}

#[tokio::test]
async fn new_books_are_in_the_list_before_anyone_asks_for_it() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    let bea = shelves.house.enroll("bea", From::App("other", "Other")).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    shelves.house.call("GET", "me", &bea, Value::Null).await;
    arrive(&shelves, 40);
    arrived(&shelves.house.server).await;
    shelves.house.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(listed(&shelves, &ada).await, 41, "nothing is left to store");
    assert_eq!(listed(&shelves, &bea).await, 41, "nor for a reader who never asked");
    shelves.house.db.execute_batch("ROLLBACK").unwrap();
}

#[tokio::test]
async fn the_list_so_far_is_shown_while_new_books_are_stored() {
    let shelves = Shelves::new();
    shelves.library("Attic", "A Fennel Morning", None);
    let ada = shelves.house.enroll("ada", PHONE).await;
    assert_eq!(listed(&shelves, &ada).await, 1);
    arrive(&shelves, 40);
    shelves.house.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let server = Arc::clone(&shelves.house.server);
    let storing = tokio::spawn(async move { arrived(&server).await });
    while !shelves.house.server.folders.is_listing() {
        tokio::task::yield_now().await;
    }
    assert_eq!(listed(&shelves, &ada).await, 1);
    assert!(!storing.is_finished(), "the new books still wait for the writer");
    shelves.house.db.execute_batch("ROLLBACK").unwrap();
    storing.await.unwrap();
    assert_eq!(listed(&shelves, &ada).await, 41);
}

#[test]
fn a_list_made_before_a_change_is_not_kept() {
    let held = Cache::default();
    let begun = held.round();
    held.keep(begun, "ada", &[], "one");
    assert_eq!(held.current("ada", &[]), Some("one"));
    held.outdate();
    assert_eq!((held.current("ada", &[]), held.any("ada", &[])), (None, Some("one")));
    held.keep(begun, "ada", &[], "late");
    assert_eq!(held.any("ada", &[]), Some("one"));
    held.forget_outdated();
    assert_eq!(held.any("ada", &[]), None, "nobody renewed it");
    held.clear();
    held.keep(begun, "ada", &[], "late");
    assert_eq!(held.any("ada", &[]), None);
    held.keep(held.round(), "ada", &[], "two");
    assert_eq!(held.current("ada", &[]), Some("two"));
}

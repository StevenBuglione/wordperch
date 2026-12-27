use std::time::Duration;

use serde_json::Value;
use wordperch_store::Error;
use wordperch_testkit::library::data::{Account, OWNER};

use super::linked::{Linked, bind};
use crate::api::access::Token;
use crate::api::account::Stop;
use crate::api::catalog::{combined, reader, with_upstream};

const REFUSED: Account = Account {
    secret: "a-key-this-library-does-not-know",
    ..OWNER
};

fn said<T>(opened: &Result<T, Stop>) -> Option<&'static str> {
    match opened {
        Ok(_) => None,
        Err(Stop::Library(code) | Stop::Fail(Error::Failure(code))) => Some(*code),
        Err(Stop::Fail(_) | Stop::Reply(_)) => Some("something else"),
    }
}

fn person(ada: &Linked) -> String {
    ada.house
        .db
        .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
        .unwrap()
}

async fn answer(ada: &Linked, path: &str) -> (u16, Option<String>) {
    let reply = ada.house.call("GET", path, &ada.cookie, Value::Null).await;
    (reply.status, reply.body["code"].as_str().map(str::to_owned))
}

async fn later(ada: &Linked, path: &str, wait: u64) -> (u16, Option<String>) {
    tokio::time::sleep(Duration::from_micros(wait)).await;
    answer(ada, path).await
}

#[tokio::test]
async fn a_request_under_way_when_another_finds_the_key_refused_says_the_same() {
    let ada = Linked::new().await;
    bind(&ada.house, &person(&ada), &REFUSED);
    let server = &ada.house.server;
    let token = Token::from(ada.cookie.split_once('=').unwrap().1.to_owned());
    let under_way = reader(server, Some(token), false).await.ok().unwrap();
    let refused = (401, Some("upstream_key_rejected".to_owned()));
    assert_eq!(answer(&ada, "books").await, refused);

    assert_eq!(said(&combined(server, &under_way).await), Some("upstream_key_rejected"));
    assert_eq!(
        said(&with_upstream(server, &under_way).await),
        Some("upstream_key_rejected")
    );
}

#[tokio::test]
async fn a_request_under_way_when_the_library_is_taken_away_says_there_is_none() {
    let ada = Linked::new().await;
    let server = &ada.house.server;
    let token = Token::from(ada.cookie.split_once('=').unwrap().1.to_owned());
    let under_way = reader(server, Some(token), false).await.ok().unwrap();
    ada.house.db.execute("DELETE FROM library_member_account", []).unwrap();
    assert_eq!(said(&combined(server, &under_way).await), Some("no_library"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn home_never_blames_the_server_for_a_refused_key() {
    let ada = Linked::new().await;
    let id = person(&ada);
    for round in 0..80_u64 {
        bind(&ada.house, &id, &REFUSED);
        let ((status, code), ..) = tokio::join!(
            later(&ada, "home", (round % 40) * 250),
            later(&ada, "books", 0),
            later(&ada, "me/shelves", 300),
            later(&ada, "authors", 600),
        );
        let known = [(401, "upstream_key_rejected"), (409, "no_library")];
        let code = code.unwrap_or_default();
        assert!(known.contains(&(status, code.as_str())), "{status} {code}");
    }
}

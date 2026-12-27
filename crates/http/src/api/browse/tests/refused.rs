use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::header;
use serde_json::{Value, json};
use wordperch_store::{Error, uuid};
use wordperch_testkit::library::data::{Account, OWNER};

use super::linked::{Linked, bind, sync};
use crate::api::access::Token;
use crate::api::account::Stop;
use crate::api::catalog::{Reader, combined, current, reader, with_upstream};
use crate::api::prepare::require_current;
use crate::api::signed_in::tests::{ORIGIN, Reply};
use crate::{Services, Tested};
use wordperch_accounts_api::reader::Reader as _;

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

async fn admitted(ada: &Linked) -> Reader {
    let token = Token::from(ada.cookie.split_once('=').unwrap().1.to_owned());
    reader(&ada.house.server, Some(token), false).await.ok().unwrap()
}

async fn at_the_end(ada: &Linked, under_way: &Reader) -> [Option<&'static str>; 3] {
    let asked = under_way.clone();
    let within = ada
        .house
        .server
        .db(move |store| store.read(|db| require_current::<Tested>(db, &asked)))
        .await
        .map_err(Stop::from);
    let asked = under_way.clone();
    let by_session = ada
        .house
        .server
        .db(move |store| {
            store.read(|db| {
                <Tested as Services>::AccountsReader::require_current(
                    db,
                    &asked.grant,
                    &asked.connection,
                    wordperch_store::now(),
                )
            })
        })
        .await
        .map_err(Stop::from);
    [
        said(&current(&ada.house.server, under_way).await),
        said(&within),
        said(&by_session),
    ]
}

#[tokio::test]
async fn a_request_that_ends_after_the_key_was_refused_never_says_signed_out() {
    let ada = Linked::new().await;
    let under_way = admitted(&ada).await;
    assert_eq!(at_the_end(&ada, &under_way).await, [None; 3]);

    bind(&ada.house, &person(&ada), &REFUSED);
    let relinked = at_the_end(&ada, &under_way).await;
    assert_eq!(
        relinked,
        [Some("upstream_unavailable"), Some("upstream_unavailable"), None]
    );

    let under_way = admitted(&ada).await;
    assert_eq!(
        answer(&ada, "books").await,
        (401, Some("upstream_key_rejected".to_owned()))
    );
    assert_eq!(at_the_end(&ada, &under_way).await, [Some("upstream_key_rejected"); 3]);
}

#[tokio::test]
async fn a_request_that_ends_after_the_library_was_taken_away_says_there_is_none() {
    let ada = Linked::new().await;
    let under_way = admitted(&ada).await;
    ada.house.db.execute("DELETE FROM library_member_account", []).unwrap();
    assert_eq!(at_the_end(&ada, &under_way).await, [Some("no_library"); 3]);
}

#[tokio::test]
async fn a_request_that_ends_after_its_session_did_says_signed_out_whatever_became_of_the_key() {
    let ada = Linked::new().await;
    let under_way = admitted(&ada).await;
    ada.house.db.execute("DELETE FROM reader_session", []).unwrap();
    assert_eq!(at_the_end(&ada, &under_way).await, [Some("sign_in_required"); 3]);

    let ada = Linked::new().await;
    bind(&ada.house, &person(&ada), &REFUSED);
    let under_way = admitted(&ada).await;
    assert_eq!(answer(&ada, "books").await.0, 401);
    ada.house.db.execute("DELETE FROM reader_session", []).unwrap();
    assert_eq!(at_the_end(&ada, &under_way).await, [Some("sign_in_required"); 3]);
}

async fn sent_from_the_queue(ada: &Linked, book: &str, key: Option<&Account>) -> [(u16, Option<String>); 3] {
    let id = person(ada);
    let refusing = || {
        if let Some(key) = key {
            bind(&ada.house, &id, key);
        }
    };
    let code = |reply: &Reply| (reply.status, reply.body["code"].as_str().map(str::to_owned));
    let note = json!({
        "id": uuid().unwrap(), "href": "one", "quote": "The lamp", "start": 0, "end": 8, "body": "Whose lamp?",
    });
    refusing();
    let note = ada
        .house
        .call("POST", &format!("books/{book}/notes"), &ada.cookie, note)
        .await;
    refusing();
    let finished = json!({ "finished": true });
    let finished = ada
        .house
        .call("PUT", &format!("me/books/{book}/marks"), &ada.cookie, finished)
        .await;
    refusing();
    let place = Request::builder()
        .method("PUT")
        .uri("/api/v2/editions/e1/progress")
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &ada.cookie)
        .header("WordPerch-Reader", &id)
        .header("Idempotency-Key", "left-on-the-train")
        .header(header::IF_NONE_MATCH, "*")
        .body(Body::from(json!({ "href": "one", "offset": 4 }).to_string()))
        .unwrap();
    let place = ada.house.send(place).await;
    [code(&note), code(&finished), code(&place)]
}

#[tokio::test]
async fn what_an_app_kept_for_later_is_not_taken_as_delivered_when_the_key_is_refused() {
    let ada = Linked::new().await;
    sync(&ada.house, &[&ada.cookie]).await;
    let listed = ada.house.call("GET", "books", &ada.cookie, Value::Null).await;
    let book = listed.body["books"][0]["id"].as_str().unwrap().to_owned();
    ada.house
        .db
        .execute(
            "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1',?,'s','v')",
            [&book],
        )
        .unwrap();
    let later = (503, Some("reader_unavailable".to_owned()));
    let later = [later.clone(), later.clone(), later];
    assert_eq!(sent_from_the_queue(&ada, &book, Some(&REFUSED)).await, later);
    assert_eq!(sent_from_the_queue(&ada, &book, None).await, later);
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

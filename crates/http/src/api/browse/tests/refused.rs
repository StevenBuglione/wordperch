use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::header;
use rusqlite::{Connection, Transaction};
use serde_json::{Value, json};
use wordperch_store::{Error, Store, uuid};
use wordperch_testkit::library::data::{Account, OWNER, RESTRICTED};

use super::linked::{LIBRARY, Linked, bind, sync};
use crate::api::access::Token;
use crate::api::account::Stop;
use crate::api::catalog::{
    Reader, combined, current, for_agent, linked, linked_sources, reader, scheduled, with_upstream,
};
use crate::api::prepare::require_current;
use crate::api::signed_in::tests::{From, ORIGIN, Reply};
use crate::api::tv::phone;
use crate::{Services, Tested};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::{Binding, Linked as Link, Upstream as _};
use wordperch_crypto::tink::Aead;
use wordperch_library_api::members::Members as _;
use wordperch_testkit::between::change_before;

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
        .query_row("SELECT principal_id FROM reader_account ORDER BY rowid", [], |row| {
            row.get(0)
        })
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

fn by_session_alone<S: Services>(db: &Connection, asked: &Reader) -> wordperch_store::Result<()> {
    S::AccountsReader::require_current(db, &asked.grant, &asked.connection, wordperch_store::now())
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
        .db(move |store| store.read(|db| by_session_alone::<Tested>(db, &asked)))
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

async fn admitted_while(ada: &Linked, meanwhile: fn(&Transaction<'_>, &Link)) -> Option<&'static str> {
    let token = ada.cookie.split_once('=').unwrap().1.to_owned();
    let asked = move |store: &Store| {
        let now = wordperch_store::now();
        <Tested as Services>::AccountsReader::reading(store, Some(&token), false, now, |db, grant, connection| {
            let link = linked::<Tested>(db, grant, &connection)?;
            store.write(|tx| {
                meanwhile(tx, &link);
                Ok::<_, Error>(())
            })?;
            linked::<Tested>(db, grant, &connection)
        })
    };
    said(&ada.house.server.db(asked).await.map_err(Stop::from))
}

#[tokio::test]
async fn a_key_refused_while_a_request_is_admitted_never_says_signed_out() {
    let ada = Linked::new().await;
    let refused = |tx: &Transaction<'_>, link: &Link| {
        <Tested as Services>::AccountsUpstream::reject_member(tx, LIBRARY, link, wordperch_store::now()).unwrap();
    };
    assert_eq!(admitted_while(&ada, refused).await, Some("upstream_key_rejected"));

    let ada = Linked::new().await;
    let taken_away = |tx: &Transaction<'_>, _: &Link| {
        tx.execute("DELETE FROM library_member_account", []).unwrap();
    };
    assert_eq!(admitted_while(&ada, taken_away).await, Some("no_library"));

    let ada = Linked::new().await;
    let signed_out = |tx: &Transaction<'_>, _: &Link| {
        tx.execute_batch("DELETE FROM library_member_account; DELETE FROM reader_session;")
            .unwrap();
    };
    assert_eq!(admitted_while(&ada, signed_out).await, Some("sign_in_required"));
}

#[tokio::test]
async fn a_refused_key_is_the_reason_as_long_as_the_refused_link_is_there() {
    let ada = Linked::new().await;
    let id = person(&ada);
    let session = admitted(&ada).await.grant.digest.to_vec();
    let server = &ada.house.server;
    bind(&ada.house, &id, &REFUSED);
    let refused = (401, Some("upstream_key_rejected".to_owned()));
    for path in [
        "books",
        "books",
        "home",
        "me/shelves",
        "authors",
        "me/lists",
        "books/one/notes",
    ] {
        assert_eq!(answer(&ada, path).await, refused, "{path}");
    }
    let reasons = [
        said(&phone(server, session.clone()).await),
        said(&scheduled(server, &id).await),
        said(&for_agent(server, &id).await),
    ];
    assert_eq!(reasons, [Some("upstream_key_rejected"); 3]);

    ada.house.db.execute("DELETE FROM reader_credential", []).unwrap();
    assert_eq!(answer(&ada, "books").await, (409, Some("no_library".to_owned())));
    let reasons = [
        said(&phone(server, session.clone()).await),
        said(&scheduled(server, &id).await),
    ];
    assert_eq!(reasons, [Some("no_library"); 2]);

    bind(&ada.house, &id, &OWNER);
    assert_eq!(answer(&ada, "books").await.0, 200);
    assert_eq!(said(&phone(server, session.clone()).await), None);
    ada.house.db.execute("DELETE FROM reader_session", []).unwrap();
    assert_eq!(said(&phone(server, session).await), Some("sign_in_required"));
}

const SECOND: &str = "member-south";

fn add_the_second(db: &Connection) {
    db.execute(
        "INSERT INTO library_connection(id,base_url) SELECT ?,base_url FROM library_connection WHERE id=?",
        [SECOND, LIBRARY],
    )
    .unwrap();
    db.execute(
        "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at,reader_accounts)
         VALUES(?,'south','South','kavita',2,X'01',0,1)",
        [SECOND],
    )
    .unwrap();
}

fn link_the_second(db: &mut Connection, aead: &Aead, reader: &str, theirs: &Account) {
    let id = theirs.id.to_string();
    let theirs = Binding {
        source: SECOND,
        upstream: &id,
        name: theirs.name,
        created: theirs.created,
        secret: theirs.secret,
        label: None,
    };
    let tx = db.transaction().unwrap();
    <Tested as Services>::AccountsUpstream::bind(&tx, aead, reader, theirs, wordperch_store::now()).unwrap();
    tx.commit().unwrap();
}

#[tokio::test]
async fn a_second_library_refused_at_any_moment_is_left_out_and_asks_to_be_linked_again() {
    let ada = Linked::new().await;
    let id = person(&ada);
    add_the_second(&ada.house.db);
    let path = std::path::PathBuf::from(ada.house.db.path().unwrap());
    let aead = ada.house.server.aead().unwrap();
    let mut again = Connection::open(&path).unwrap();
    let mut landings = 0;
    loop {
        link_the_second(&mut again, &aead, &id, &OWNER);
        let under_way = admitted(&ada).await;
        let reader = id.clone();
        let refused = move |db: &mut Connection| {
            let link = <Tested as Services>::AccountsUpstream::scheduled(db, &reader, SECOND).unwrap();
            let tx = db.transaction().unwrap();
            <Tested as Services>::AccountsUpstream::reject_member(&tx, SECOND, &link, wordperch_store::now()).unwrap();
            tx.commit().unwrap();
        };
        let ask = |db: &Connection| linked_sources::<Tested>(db, &under_way);
        let Some(found) = change_before(landings, &path, refused, ask).unwrap() else {
            break;
        };
        let found: Vec<String> = found.unwrap().into_iter().map(|source| source.connection).collect();
        assert_eq!(found, [LIBRARY], "before statement {landings}");
        let members = <Tested as Services>::AccountsUpstream::members(&again, &id).unwrap();
        let second = members.iter().find(|member| member.id == "south").unwrap();
        assert_eq!(second.state, "needs_relink");
        landings += 1;
    }
    assert!(landings > 1, "{landings}");
}

#[tokio::test]
async fn home_names_the_library_to_link_again_beside_the_books_of_the_others() {
    let ada = Linked::new().await;
    sync(&ada.house, &[&ada.cookie]).await;
    let id = person(&ada);
    add_the_second(&ada.house.db);
    let aead = ada.house.server.aead().unwrap();
    let mut again = Connection::open(ada.house.db.path().unwrap()).unwrap();
    let bea = ada.house.enroll("bea", From::App("tablet", "Tablet")).await;
    let hers: String = again
        .query_row(
            "SELECT principal_id FROM reader_account WHERE principal_id<>?",
            [&id],
            |row| row.get(0),
        )
        .unwrap();
    bind(&ada.house, &hers, &RESTRICTED);
    let home = async |cookie: &str| {
        let reply = ada.house.call("GET", "home", cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        (
            reply.body["books"].as_array().unwrap().len(),
            reply.body["linkAgain"].clone(),
        )
    };
    let (books, named) = home(&ada.cookie).await;
    assert!(books > 0);
    assert_eq!(named, Value::Null);

    link_the_second(&mut again, &aead, &id, &REFUSED);
    for _ in 0..2 {
        assert_eq!(home(&ada.cookie).await, (books, json!(["South"])));
    }
    assert_eq!(home(&bea).await.1, Value::Null, "only the reader whose link it is");

    link_the_second(&mut again, &aead, &id, &OWNER);
    assert_eq!(home(&ada.cookie).await.1, Value::Null);

    link_the_second(&mut again, &aead, &id, &REFUSED);
    assert_eq!(home(&ada.cookie).await.1, json!(["South"]));
    again
        .execute("UPDATE library_member SET enabled=0 WHERE connection_id=?", [SECOND])
        .unwrap();
    assert_eq!(home(&ada.cookie).await, (books, Value::Null));
    again
        .execute("UPDATE library_member SET enabled=1 WHERE connection_id=?", [SECOND])
        .unwrap();
    assert_eq!(home(&ada.cookie).await.1, json!(["South"]));

    let unlinked = ada
        .house
        .call("DELETE", "me/libraries/south", &ada.cookie, Value::Null)
        .await;
    assert!((200..300).contains(&unlinked.status), "{}", unlinked.body);
    assert_eq!(home(&ada.cookie).await, (books, Value::Null));

    link_the_second(&mut again, &aead, &id, &REFUSED);
    assert_eq!(home(&ada.cookie).await.1, json!(["South"]));
    let tx = again.transaction().unwrap();
    <Tested as Services>::LibraryMembers::remove(&tx, SECOND, wordperch_store::now()).unwrap();
    tx.commit().unwrap();
    assert_eq!(home(&ada.cookie).await, (books, Value::Null));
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

async fn shown_to(ada: &Linked, cookie: &str) -> Vec<String> {
    let listed = ada.house.call("GET", "books", cookie, Value::Null).await;
    let books = listed.body["books"].as_array().unwrap();
    books
        .iter()
        .map(|book| book["id"].as_str().unwrap().to_owned())
        .collect()
}

async fn with_two_libraries_and_one_refused() -> (Linked, String, Vec<String>, Vec<String>) {
    let ada = Linked::new().await;
    let id = person(&ada);
    let bea = ada.house.enroll("bea", From::App("tablet", "Tablet")).await;
    let hers: String = ada
        .house
        .db
        .query_row(
            "SELECT principal_id FROM reader_account WHERE principal_id<>?",
            [&id],
            |row| row.get(0),
        )
        .unwrap();
    bind(&ada.house, &hers, &RESTRICTED);
    sync(&ada.house, &[&ada.cookie, &bea]).await;
    let (books, her_books) = (shown_to(&ada, &ada.cookie).await, shown_to(&ada, &bea).await);
    add_the_second(&ada.house.db);
    let aead = ada.house.server.aead().unwrap();
    let mut again = Connection::open(ada.house.db.path().unwrap()).unwrap();
    for reader in [&id, &hers] {
        link_the_second(&mut again, &aead, reader, &OWNER);
        bind(&ada.house, reader, &REFUSED);
    }
    (ada, bea, books, her_books)
}

#[tokio::test]
async fn a_book_of_the_refused_library_is_not_called_gone_while_another_library_works() {
    let (ada, _, books, _) = with_two_libraries_and_one_refused().await;
    let book = &books[0];
    ada.house
        .db
        .execute(
            "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1',?,'s','v')",
            [book],
        )
        .unwrap();
    let paths = [
        "books/BOOK",
        "books/BOOK/detail",
        "books/BOOK/cover",
        "books/BOOK/bookmarks",
        "books/BOOK/xray",
        "books/BOOK/recap-scopes",
        "books/BOOK/catch-up",
        "books/BOOK/suggestions",
        "me/ai/books/BOOK/space",
        "editions/e1/progress",
        "editions/e1/manifest",
        "editions/e1/chapters",
        "editions/e1/content",
    ]
    .map(|path| path.replace("BOOK", book))
    .into_iter()
    .collect::<Vec<_>>();
    let refused = (401, Some("upstream_key_rejected".to_owned()));
    let mut otherwise = Vec::new();
    for path in paths.iter().chain(&paths) {
        let told = answer(&ada, path).await;
        if told != refused {
            otherwise.push((path, told));
        }
    }
    assert!(otherwise.is_empty(), "{otherwise:?}");
    let later = (503, Some("reader_unavailable".to_owned()));
    let later = [later.clone(), later.clone(), later];
    assert_eq!(sent_from_the_queue(&ada, book, None).await, later);
}

#[tokio::test]
async fn a_book_the_refused_link_never_showed_stays_not_found() {
    let (ada, bea, books, hers) = with_two_libraries_and_one_refused().await;
    let gone = (404, Some("book_not_found".to_owned()));
    let hidden = books.iter().find(|book| !hers.contains(book)).unwrap();
    let ask = async |cookie: &str, book: &str| {
        let reply = ada
            .house
            .call("GET", &format!("books/{book}"), cookie, Value::Null)
            .await;
        (reply.status, reply.body["code"].as_str().map(str::to_owned))
    };
    let refused = (401, Some("upstream_key_rejected".to_owned()));
    assert_eq!(ask(&bea, &hers[0]).await, refused);
    assert_eq!(ask(&bea, hidden).await, gone);
    assert_eq!(ask(&ada.cookie, hidden).await, refused);
    assert_eq!(ask(&ada.cookie, "no-such-book").await, gone);

    ada.house
        .db
        .execute("DELETE FROM reader_credential WHERE provider<>?", [SECOND])
        .unwrap();
    assert_eq!(ask(&ada.cookie, &books[0]).await, gone);
}

#[tokio::test]
async fn a_refused_key_is_told_once_to_the_readers_other_open_pages() {
    let (ada, bea, books, _) = with_two_libraries_and_one_refused().await;
    let mark = async |cookie: &str| {
        let now = ada.house.call("GET", "devices/now", cookie, Value::Null).await;
        now.body["changed"].as_str().unwrap().to_owned()
    };
    let (before, theirs) = (mark(&ada.cookie).await, mark(&bea).await);
    let path = format!("books/{}", books[0]);
    answer(&ada, &path).await;
    let told = mark(&ada.cookie).await;
    assert_ne!(told, before);
    answer(&ada, &path).await;
    assert_eq!(mark(&ada.cookie).await, told);
    assert_eq!(mark(&bea).await, theirs);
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
        assert_eq!((status, code.as_deref()), (401, Some("upstream_key_rejected")));
    }
}

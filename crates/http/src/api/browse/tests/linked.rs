use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_accounts_api::upstream::{Binding, Upstream as _};
use wordperch_content::helper::Helper;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_store::now;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{Account, OWNER};

use crate::api::catalog_sync;
use crate::api::signed_in::tests::{From, House};
use crate::{Services, Tested};

pub(in crate::api) const LIBRARY: &str = "member-north";

pub(in crate::api) struct Linked {
    pub(in crate::api) house: House,
    pub(in crate::api) cookie: String,
    pub(super) kavita: FakeKavita,
}

pub(in crate::api) fn connect(house: &mut House) -> FakeKavita {
    let kavita = FakeKavita::start().unwrap();
    let server = Arc::get_mut(&mut house.server).unwrap();
    server.config.identity.allow_http = true;
    house
        .db
        .execute(
            "INSERT INTO library_connection(id,base_url) VALUES(?,?)",
            [LIBRARY, kavita.base().trim_end_matches('/')],
        )
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at,reader_accounts)
             VALUES(?,'north','North','kavita',1,X'01',0,1)",
            [LIBRARY],
        )
        .unwrap();
    kavita
}

pub(in crate::api) fn bind(house: &House, reader: &str, theirs: &Account) {
    let id = theirs.id.to_string();
    let account = Binding {
        source: LIBRARY,
        upstream: &id,
        name: theirs.name,
        created: theirs.created,
        secret: theirs.secret,
        label: None,
    };
    let aead = house.server.aead().unwrap();
    house
        .server
        .store()
        .unwrap()
        .write(|tx| <Tested as Services>::AccountsUpstream::bind(tx, &aead, reader, account, now()))
        .unwrap();
}

pub(in crate::api) async fn sync(house: &House, readers: &[&str]) {
    house
        .db
        .execute(
            "UPDATE catalog_sync SET started_at=started_at-7200,finished_at=finished_at-7200",
            [],
        )
        .unwrap();
    let since = now() - 3600;
    for cookie in readers {
        let reply = house
            .call_from(From::OldApp, ("GET", "books"), cookie, Value::Null)
            .await;
        assert_eq!(reply.status, 200, "{}", reply.body);
    }
    let running = Arc::new(Mutex::new(HashSet::new()));
    for _ in 0..200 {
        catalog_sync::round(&house.server, &running).await.unwrap();
        let finished: i64 = house
            .db
            .query_row(
                "SELECT count(*) FROM catalog_sync WHERE finished_at>? AND finished_at>=started_at AND failure IS NULL",
                [since],
                |row| row.get(0),
            )
            .unwrap();
        if usize::try_from(finished).unwrap() >= readers.len() && running.lock().unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the library was not synced for {} readers", readers.len());
}

impl Linked {
    pub(in crate::api) async fn new() -> Self {
        Self::checked_by(None).await
    }

    pub(in crate::api) async fn checked_by(helper: Option<Helper>) -> Self {
        let mut house = House::new();
        let kavita = connect(&mut house);
        Arc::get_mut(&mut house.server).unwrap().prepare.helper = helper;
        let cookie = house.enroll("ada", From::App("phone", "Phone")).await;
        let ada: String = house
            .db
            .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
            .unwrap();
        bind(&house, &ada, &OWNER);
        Self { house, cookie, kavita }
    }

    pub(in crate::api) fn allow_only(&self, section: &str) {
        self.house
            .db
            .execute(
                "INSERT INTO reader_permission(principal_id,libraries,updated_at) SELECT principal_id,?,0 FROM reader_account",
                [format!("[\"{section}\"]")],
            )
            .unwrap();
    }

    async fn titles(&self, path: &str) -> Vec<String> {
        let reply = self.house.call("GET", path, &self.cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        let books = reply.body["books"].as_array().unwrap();
        let mut titles: Vec<String> = books.iter().map(|b| b["title"].as_str().unwrap().to_owned()).collect();
        titles.sort();
        titles
    }

    pub(super) async fn id_of(&self, path: &str, title: &str) -> String {
        let reply = self.house.call("GET", path, &self.cookie, Value::Null).await;
        let books = reply.body["books"].as_array().unwrap();
        let book = books.iter().find(|b| b["title"] == title).unwrap();
        book["id"].as_str().unwrap().to_owned()
    }

    async fn ask(&self, path: &str) -> Value {
        let reply = self.house.call("GET", path, &self.cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    pub(super) fn synced(&self) -> i64 {
        self.house.count("SELECT count(*) FROM catalog_book")
    }
}

#[tokio::test]
async fn the_only_linked_library_shows_its_books_before_its_first_sync() {
    let ada = Linked::new().await;
    for path in ["home", "books"] {
        assert_eq!(
            ada.titles(path).await,
            ["Old Ledger", "Riverside Tales", "The Lantern"],
            "{path}"
        );
    }
    for path in ["home?query=ledger", "books?query=ledger"] {
        assert_eq!(ada.titles(path).await, ["Old Ledger"], "{path}");
    }
    assert_eq!(ada.synced(), 0, "the books came from the library itself");
}

#[tokio::test]
async fn an_empty_library_shows_its_first_books_while_they_are_stored() {
    type Syncing = <Tested as Services>::LibraryCatalogSync;
    let ada = Linked::new().await;
    let ada_id: String = ada
        .house
        .db
        .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
        .unwrap();
    let store = ada.house.server.store().unwrap();
    let now = now();
    store
        .write(|tx| -> wordperch_store::Result<()> { Ok(Syncing::begin(tx, &ada_id, LIBRARY, now)?) })
        .unwrap();
    ada.house
        .db
        .execute("UPDATE catalog_sync SET finished_at=started_at", [])
        .unwrap();
    store
        .write(|tx| -> wordperch_store::Result<()> {
            Syncing::begin(tx, &ada_id, LIBRARY, now)?;
            Ok(Syncing::totals(tx, &ada_id, LIBRARY, 3, 0)?)
        })
        .unwrap();
    for path in ["home", "books"] {
        assert_eq!(
            ada.titles(path).await,
            ["Old Ledger", "Riverside Tales", "The Lantern"],
            "{path}"
        );
        assert_eq!(ada.ask(path).await["arriving"], "loading", "{path}");
    }
    assert_eq!(ada.synced(), 0);
}

#[tokio::test]
async fn a_section_the_owner_did_not_share_stays_out_before_the_first_sync() {
    let ada = Linked::new().await;
    ada.allow_only("@north/2");
    for path in ["home", "books"] {
        assert_eq!(ada.titles(path).await, ["Old Ledger"], "{path}");
    }
    for path in ["home?query=lantern", "books?query=lantern"] {
        assert_eq!(ada.titles(path).await, Vec::<String>::new(), "{path}");
    }
    assert_eq!(ada.synced(), 0);
}

#[tokio::test]
async fn a_book_joined_to_another_copy_keeps_the_joined_id_before_the_first_sync() {
    let ada = Linked::new().await;
    let own = ada.id_of("books", "The Lantern").await;
    let db = &ada.house.db;
    db.execute("INSERT INTO library_series(id) VALUES('kept')", []).unwrap();
    db.execute("INSERT INTO work_alias(alias,work_id) VALUES(?,'kept')", [&own])
        .unwrap();
    for path in ["home", "books"] {
        assert_eq!(ada.id_of(path, "The Lantern").await, "kept", "{path}");
    }
    assert_eq!(ada.synced(), 0);
}

#[tokio::test]
async fn a_series_says_whether_its_description_is_its_own_or_its_first_books() {
    let ada = Linked::new().await;
    ada.titles("books").await;
    catalog_sync::round(&ada.house.server, &Arc::default()).await.unwrap();
    for _ in 0..200 {
        if ada.house.count("SELECT count(*) FROM catalog_sync WHERE finished_at>0") > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let set = |sql: &str, words: &str| assert_eq!(ada.house.db.execute(sql, [words]).unwrap(), 1);
    let of_the_book = "Mara leaves an iron key with Jory by the river.";
    set(
        "UPDATE catalog_book SET summary=? WHERE upstream_chapter=102",
        of_the_book,
    );
    let of_the_series = |words: &str| {
        set(
            "UPDATE catalog_series SET summary=?, total_for=changed_at, total_checked_at=unixepoch() WHERE upstream_id=10",
            words,
        );
    };

    for (words, whose) in [(of_the_book, "book"), ("Two winters in one river town.", "series")] {
        of_the_series(words);
        let page = ada.ask("series/%40north%2F10").await;
        let second = (whose == "book").then(|| page["books"][1]["id"].clone());
        assert_eq!((&page["summary"], &page["summaryOf"]), (&json!(words), &json!(whose)));
        assert_eq!(page.get("summaryBook"), second.as_ref());
    }
}

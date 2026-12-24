use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use wordperch_accounts_api::upstream::{Binding, Upstream as _};
use wordperch_content::helper::Helper;
use wordperch_store::now;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::OWNER;

use crate::api::catalog_sync;
use crate::api::signed_in::tests::{From, House};
use crate::{Services, Tested};

pub(super) const LIBRARY: &str = "member-north";

pub(in crate::api) struct Linked {
    pub(in crate::api) house: House,
    pub(in crate::api) cookie: String,
    _kavita: FakeKavita,
}

impl Linked {
    pub(in crate::api) async fn new() -> Self {
        Self::checked_by(None).await
    }

    pub(in crate::api) async fn checked_by(helper: Option<Helper>) -> Self {
        let kavita = FakeKavita::start().unwrap();
        let mut house = House::new();
        let server = Arc::get_mut(&mut house.server).unwrap();
        server.config.identity.allow_http = true;
        server.prepare.helper = helper;
        let cookie = house.enroll("ada", From::App("phone", "Phone")).await;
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
        let id = OWNER.id.to_string();
        let account = Binding {
            source: LIBRARY,
            upstream: &id,
            name: OWNER.name,
            created: OWNER.created,
            secret: OWNER.secret,
            label: None,
        };
        let ada: String = house
            .db
            .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
            .unwrap();
        let aead = house.server.aead().unwrap();
        house
            .server
            .store()
            .unwrap()
            .write(|tx| <Tested as Services>::AccountsUpstream::bind(tx, &aead, &ada, account, now()))
            .unwrap();
        Self {
            house,
            cookie,
            _kavita: kavita,
        }
    }

    pub(in crate::api) async fn sync(&self) {
        let done = "SELECT count(*) FROM catalog_sync WHERE finished_at>0";
        let running = "SELECT count(*) FROM server_job WHERE state IN ('queued','running')";
        catalog_sync::round(&self.house.server, &Arc::default()).await.unwrap();
        for _ in 0..200 {
            if self.house.count(done) > 0 && self.house.count(running) == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the library was not synced");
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

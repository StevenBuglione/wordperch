use std::collections::BTreeSet;

use axum::body::Body;
use axum::extract::Request;
use axum::http::header;
use serde_json::{Value, json};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{Account, OWNER, READER, RESTRICTED};

use super::Shelves;
use crate::api::browse::next_in_series;
use crate::api::browse::tests::linked::{bind, connect, sync};
use crate::api::catalog::scheduled;
use crate::api::signed_in::tests::{ORIGIN, Reply};

pub(super) const REFUSED: Account = Account {
    secret: "a-key-this-library-does-not-know",
    ..OWNER
};

struct Lent {
    home: Shelves,
    _north: FakeKavita,
    ada: String,
    bea: String,
    lantern: String,
}

impl Lent {
    async fn from_a_linked_library(beside_a_folder: bool) -> Self {
        let (home, north) = Shelves::reaching(connect);
        let ada = home.enroll("ada").await;
        let bea = home.enroll("bea").await;
        let hers = home.id("bea");
        let cellar = home.library("Cellar", "The Iron Gate", (!beside_a_folder).then_some(&hers));
        bind(&home.house, &home.id("ada"), &OWNER);
        home.only_sees("bea", &[&cellar]);
        sync(&home.house, &[&ada]).await;
        let lantern = home.called(&ada, "The Lantern").await;
        let lent = home.lends(&ada, &lantern, &home.id("bea")).await;
        assert_eq!(lent.status, 201, "{}", lent.body);
        let opened = home.prepares(&bea, &lantern).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        Self {
            home,
            _north: north,
            ada,
            bea,
            lantern,
        }
    }

    fn link(&self, theirs: &Account) {
        bind(&self.home.house, &self.home.id("ada"), theirs);
    }

    fn ended(&self) -> Option<String> {
        self.home
            .house
            .db
            .query_row("SELECT ended_reason FROM book_loan", [], |row| row.get(0))
            .unwrap()
    }

    async fn is_paused(&self) {
        for (status, body) in self.asked_by_the_borrower().await {
            assert_eq!((status, body["code"].as_str()), (503, Some("loan_paused")), "{body}");
            assert!(!body.to_string().contains("key_rejected"), "{body}");
        }
    }

    async fn asked_by_the_borrower(&self) -> Vec<(u16, Value)> {
        let mut answers = Vec::new();
        for path in ["", "/notes", "/cover"] {
            let path = format!("books/{}{path}", self.lantern);
            let reply = self.home.house.call("GET", &path, &self.bea, Value::Null).await;
            answers.push((reply.status, reply.body));
        }
        let reply = self.home.prepares(&self.bea, &self.lantern).await;
        answers.push((reply.status, reply.body));
        answers
    }
}

#[tokio::test]
async fn a_lenders_refused_link_only_pauses_the_loan_and_the_borrower_never_learns_why() {
    for beside_a_folder in [true, false] {
        let lent = Lent::from_a_linked_library(beside_a_folder).await;
        lent.link(&REFUSED);
        lent.is_paused().await;
        lent.is_paused().await;
        assert_eq!(lent.ended(), None);
        assert_eq!(lent.home.borrowed(&lent.bea).await.len(), 1, "the loan stays on Home");

        lent.link(&OWNER);
        let opened = lent.home.prepares(&lent.bea, &lent.lantern).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        assert_eq!(lent.ended(), None);
    }
}

#[tokio::test]
async fn a_paused_loan_still_ends_at_once_when_it_is_taken_back() {
    for beside_a_folder in [true, false] {
        let lent = Lent::from_a_linked_library(beside_a_folder).await;
        let seen = format!("books/{}/loans", lent.lantern);
        let seen = lent.home.house.call("GET", &seen, &lent.ada, Value::Null).await.body;
        let loan = format!("loans/{}", seen["lent"][0]["id"].as_str().unwrap());
        lent.link(&REFUSED);
        assert_eq!(lent.home.prepares(&lent.bea, &lent.lantern).await.status, 503);
        let back = lent.home.house.call("DELETE", &loan, &lent.ada, Value::Null).await;
        assert_eq!(back.status, 204, "{beside_a_folder} {}", back.body);
        assert_eq!(lent.ended().as_deref(), Some("recalled"));
        assert_eq!(lent.home.prepares(&lent.bea, &lent.lantern).await.status, 404);
    }
}

#[tokio::test]
async fn a_loan_ends_at_once_when_the_lender_really_loses_the_library() {
    type Loses = fn(&Lent);
    let ways: [(&str, Loses); 4] = [
        ("the link is taken away", |lent| {
            lent.home.change("DELETE FROM library_member_account", []);
        }),
        ("a refused link is taken away", |lent| {
            lent.link(&REFUSED);
            lent.home.change("DELETE FROM library_member_account", []);
        }),
        ("the library is turned off", |lent| {
            lent.home
                .change("UPDATE library_member SET enabled=0 WHERE key='north'", []);
        }),
        ("the lender is turned off", |lent| lent.home.turn_off("ada")),
    ];
    for beside_a_folder in [true, false] {
        for (way, loses) in ways {
            let lent = Lent::from_a_linked_library(beside_a_folder).await;
            loses(&lent);
            let asked = lent.home.prepares(&lent.bea, &lent.lantern).await;
            assert_eq!(asked.status, 404, "{way} {beside_a_folder} {}", asked.body);
            assert_eq!(
                lent.ended().as_deref(),
                Some("lender_lost_access"),
                "{way} {beside_a_folder}"
            );
        }
    }
}

#[tokio::test]
async fn a_borrowers_refused_link_is_never_told_to_the_lender() {
    let (home, _north) = Shelves::reaching(connect);
    let attic = home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    home.enroll("bea").await;
    let bea = home.id("bea");
    home.only_sees("bea", &[]);
    home.only_sees("ada", &[&attic]);
    bind(&home.house, &bea, &REFUSED);
    let road = home.called(&ada, "The Lantern Road").await;
    for _ in 0..2 {
        let asked = home.lends(&ada, &road, &bea).await;
        assert_eq!(asked.body["code"], "invalid_loan", "{}", asked.body);
    }
    bind(&home.house, &bea, &OWNER);
    let lent = home.lends(&ada, &road, &bea).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
}

impl Shelves {
    pub(super) async fn lends(&self, cookie: &str, book: &str, to: &str) -> Reply {
        let path = format!("books/{book}/loans");
        self.house.call("POST", &path, cookie, json!({ "borrower": to })).await
    }

    pub(in crate::api) async fn prepares(&self, cookie: &str, book: &str) -> Reply {
        let path = format!("books/{book}/prepare");
        for _ in 0..200 {
            let reply = self.house.call("POST", &path, cookie, json!({})).await;
            if reply.status != 202 {
                return reply;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("{book} is still being prepared");
    }

    async fn at_home(&self, cookie: &str) -> Value {
        let home = self.house.call("GET", "home", cookie, Value::Null).await;
        assert_eq!(home.status, 200, "{}", home.body);
        home.body
    }

    async fn borrowed(&self, cookie: &str) -> Vec<Value> {
        let mut home = self.at_home(cookie).await;
        let shelves = home["shelves"].as_array_mut().unwrap();
        let row = shelves.iter_mut().find(|shelf| shelf["id"] == "borrowed");
        row.map_or_else(Vec::new, |row| row["books"].as_array().unwrap().clone())
    }

    pub(in crate::api) async fn called(&self, cookie: &str, title: &str) -> String {
        let books = self.books(cookie).await;
        books.into_iter().find(|(name, _)| name == title).unwrap().1
    }
}

#[tokio::test]
async fn a_book_in_a_folder_is_lent_and_opened_and_comes_back_with_the_lenders_access() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let carl = home.enroll("carl").await;
    let (bea_id, carl_id) = (home.id("bea"), home.id("carl"));
    home.only_sees("bea", &[&cellar]);
    let lantern = home.called(&ada, "The Lantern Road").await;
    assert_eq!(home.prepares(&bea, &lantern).await.status, 404);

    let path = format!("books/{lantern}/loans");
    let offered = home.house.call("GET", &path, &ada, Value::Null).await;
    let offered: Vec<&str> = offered.body["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|person| person["name"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["bea", "carl"]);

    let has_it = home.lends(&ada, &lantern, &carl_id).await;
    assert_eq!(has_it.body["code"], "borrower_has_book", "{}", has_it.body);
    let lent = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    let opened = home.prepares(&bea, &lantern).await;
    assert_eq!(opened.status, 200, "{}", opened.body);

    home.only_sees("carl", &[]);
    let nowhere = home.lends(&ada, &lantern, &carl_id).await;
    assert_eq!(nowhere.body["code"], "invalid_loan", "{}", nowhere.body);
    home.turn_off("carl");
    let gone = home.lends(&ada, &lantern, &carl_id).await;
    assert_eq!(gone.body["code"], "invalid_loan", "{}", gone.body);
    assert_eq!(home.house.call("GET", "books", &carl, Value::Null).await.status, 401);

    home.only_sees("ada", &[&cellar]);
    assert_eq!(
        home.prepares(&bea, &lantern).await.status,
        404,
        "the lender can't open it"
    );
    home.only_sees("ada", &[&attic]);
    assert_eq!(home.prepares(&bea, &lantern).await.status, 404, "the loan has ended");
}

#[tokio::test]
async fn a_borrowers_age_limit_holds_for_a_book_in_a_folder() {
    let (home, _north) = Shelves::reaching(connect);
    home.library("Attic", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    home.enroll("bea").await;
    let bea = home.id("bea");
    bind(&home.house, &bea, &RESTRICTED);
    home.only_sees("bea", &[&cellar]);
    let lantern = home.called(&ada, "The Lantern Road").await;
    home.rate("The Lantern Road", 16);
    let refused = home.lends(&ada, &lantern, &bea).await;
    assert_eq!(refused.body["code"], "loan_age_limit", "{}", refused.body);
    home.rate("The Lantern Road", 6);
    let lent = home.lends(&ada, &lantern, &bea).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
}

#[tokio::test]
async fn a_book_from_a_library_the_borrower_is_not_linked_to_stands_on_home() {
    let (home, _north) = Shelves::reaching(connect);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let bea_id = home.id("bea");
    bind(&home.house, &home.id("ada"), &OWNER);
    home.only_sees("bea", &[&cellar]);
    sync(&home.house, &[&ada]).await;
    let lantern = home.called(&ada, "The Lantern").await;
    assert_eq!(home.borrowed(&bea).await, Vec::<Value>::new());

    let lent = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    let [shown] = home.borrowed(&bea).await.try_into().unwrap();
    assert_eq!(
        (
            &shown["id"],
            &shown["title"],
            &shown["author"],
            &shown["loan"]["lender"]
        ),
        (
            &json!(lantern),
            &json!("The Lantern"),
            &json!("Mara Quill"),
            &json!("ada")
        )
    );
    assert_eq!(home.books(&bea).await.len(), 1, "a loan is no access to the library");

    let mark = format!("me/books/{lantern}/marks");
    let queued = home.house.call("PUT", &mark, &bea, json!({ "next": true })).await;
    assert!(queued.status < 300, "{}", queued.body);
    let next = home.at_home(&bea).await["featured"].take();
    assert_eq!((&next["id"], &next["loan"]["lender"]), (&json!(lantern), &json!("ada")));

    let loan = shown["loan"]["id"].as_str().unwrap();
    let back = home
        .house
        .call("DELETE", &format!("loans/{loan}"), &bea, Value::Null)
        .await;
    assert_eq!(back.status, 204, "{}", back.body);
    let after = home.at_home(&bea).await.to_string();
    assert!(!after.contains(&lantern), "{after}");
}

#[tokio::test]
async fn a_borrowers_age_limit_holds_for_a_library_they_are_not_linked_to() {
    let (home, _north) = Shelves::reaching(connect);
    let main = FakeKavita::start().unwrap();
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let bea_id = home.id("bea");
    bind(&home.house, &home.id("ada"), &OWNER);
    home.main_library("bea", &main, &RESTRICTED);
    sync(&home.house, &[&ada, &bea]).await;
    let theirs = home.books(&ada).await;
    let of = |title: &str| theirs.iter().find(|(name, _)| name == title).unwrap().1.clone();
    let (riverside, lantern) = (of("Riverside Tales"), of("The Lantern"));

    let refused = home.lends(&ada, &riverside, &bea_id).await;
    assert_eq!(refused.body["code"], "loan_age_limit", "{}", refused.body);
    let lent = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    assert_eq!(home.borrowed(&bea).await.len(), 1);
    assert_eq!(home.prepares(&bea, &lantern).await.status, 200);

    let rated = |rating: i64| {
        home.change(
            "UPDATE catalog_book SET age_rating=? WHERE connection_id='member-north' AND title='The Iron Key'",
            [rating],
        );
    };
    rated(16);
    assert_eq!(
        home.borrowed(&bea).await,
        Vec::<Value>::new(),
        "a later book of the series is rated up"
    );
    assert_eq!(home.prepares(&bea, &lantern).await.status, 404);
    let told = home.house.call("GET", "me/inbox", &bea, Value::Null).await.body;
    let message = told["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "loan");
    assert_eq!(
        message.unwrap()["bookId"],
        Value::Null,
        "the message stays without a link"
    );
    rated(0);
    assert_eq!(home.borrowed(&bea).await.len(), 1, "the loan was never ended");
}

#[tokio::test]
async fn the_strictest_copy_of_a_lent_book_decides_and_somebody_elses_own_copy_does_not() {
    let (home, _north) = Shelves::reaching(connect);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    home.enroll("bea").await;
    let carl = home.enroll("carl").await;
    let bea = home.id("bea");
    home.library("Attic", "The Lantern Road", None);
    home.library("His", "The Lantern Road", Some(&home.id("carl")));
    bind(&home.house, &bea, &RESTRICTED);
    home.only_sees("bea", &[&cellar]);
    let lantern = home.called(&ada, "The Lantern Road").await;
    home.books(&carl).await;
    home.change(
        "UPDATE catalog_book SET book_id=? WHERE title='The Lantern Road'",
        [&lantern],
    );
    let rate = |private: &str, rating: i64| {
        home.change(
            &format!(
                "UPDATE catalog_book SET age_rating=? WHERE title='The Lantern Road'
                 AND copy_id {private} IN (SELECT id FROM private_copy)"
            ),
            [rating],
        );
    };
    rate("NOT", 16);
    rate("", 6);
    let refused = home.lends(&ada, &lantern, &bea).await;
    assert_eq!(refused.body["code"], "loan_age_limit", "{}", refused.body);
    rate("NOT", 6);
    rate("", 16);
    let lent = home.lends(&ada, &lantern, &bea).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
}

#[tokio::test]
async fn the_next_book_of_a_series_is_found_in_an_added_library() {
    let (home, _north) = Shelves::reaching(connect);
    home.library("Attic", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    bind(&home.house, &home.id("ada"), &READER);
    sync(&home.house, &[&ada]).await;
    let (first, second) = (
        home.called(&ada, "The Lantern").await,
        home.called(&ada, "The Iron Key").await,
    );
    let server = &home.house.server;
    let reader = scheduled(server, &home.id("ada")).await.ok().unwrap();
    assert_eq!(next_in_series(server, &reader, &first).await, Some(second.clone()));
    assert_eq!(next_in_series(server, &reader, &second).await, None);
}

#[tokio::test]
async fn a_loan_gives_no_file_shows_the_lender_no_reading_and_leaves_the_borrowers_notes() {
    let (home, _north) = Shelves::reaching(connect);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let bea_id = home.id("bea");
    home.only_sees("bea", &[&cellar]);
    let lantern = home.called(&ada, "The Lantern Road").await;
    let (loans, notes) = (format!("books/{lantern}/loans"), format!("books/{lantern}/notes"));
    let lent = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    let edition = home.prepares(&bea, &lantern).await.body["editionId"]
        .as_str()
        .unwrap()
        .to_owned();

    let file = format!("editions/{edition}/content-link");
    let asked = home.house.call("POST", &file, &bea, json!({})).await;
    assert_eq!(asked.body["code"], "download_denied", "{}", asked.body);
    let own = home.house.call("POST", &file, &ada, json!({})).await;
    assert!(own.status < 300, "the lender keeps their file: {}", own.body);

    let quote: String = home
        .house
        .db
        .query_row(
            "SELECT substr(text,1,8) FROM reading_resource WHERE edition_id=?",
            [&edition],
            |row| row.get(0),
        )
        .unwrap();
    let note = json!({
        "id": "0f7c2f1e-4a55-4f0e-9d8a-1c2b3d4e5f60", "body": "Lit by whom?", "quote": quote,
        "href": "one.xhtml", "start": 0, "end": 8, "chapter": 1,
    });
    let written = home.house.call("POST", &notes, &bea, note).await;
    assert_eq!(written.status, 201, "{}", written.body);

    let seen = home.house.call("GET", &loans, &ada, Value::Null).await.body;
    let told: BTreeSet<&str> = seen["lent"][0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(told, BTreeSet::from(["borrower", "dueAt", "id"]), "{seen}");
    assert_eq!(seen["lent"][0]["borrower"], "bea");
    let theirs = home.house.call("GET", &notes, &ada, Value::Null).await.body;
    assert_eq!(theirs["notes"], json!([]));

    let loan = format!("loans/{}", seen["lent"][0]["id"].as_str().unwrap());
    assert_eq!(home.house.call("DELETE", &loan, &ada, Value::Null).await.status, 204);
    let told = home.house.call("GET", "me/inbox", &bea, Value::Null).await.body;
    assert!(told.to_string().contains("ada asked for"), "{told}");
    assert_eq!(home.prepares(&bea, &lantern).await.status, 404);

    let kept = |of: &Value| of["notes"][0]["body"].clone();
    let again = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(again.status, 201, "{}", again.body);
    let borrowed = home.house.call("GET", &notes, &bea, Value::Null).await.body;
    assert_eq!(kept(&borrowed), "Lit by whom?", "{borrowed}");
    home.change("UPDATE book_loan SET due_at=1", []);
    home.change("DELETE FROM reader_permission WHERE principal_id=?", [&bea_id]);
    let owned = home.house.call("GET", &notes, &bea, Value::Null).await.body;
    assert_eq!(kept(&owned), "Lit by whom?", "the book is their own now: {owned}");
}

#[tokio::test]
async fn a_loan_holds_through_another_library_when_the_lender_loses_the_first() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    let loft = home.library("Loft", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    home.only_sees("bea", &[&cellar]);
    let lantern = home.called(&ada, "The Lantern Road").await;
    home.change(
        "UPDATE library_copy SET work_id=? WHERE id IN (SELECT copy_id FROM catalog_book WHERE title='The Lantern Road')",
        [&lantern],
    );
    home.change(
        "UPDATE catalog_book SET book_id=? WHERE title='The Lantern Road'",
        [&lantern],
    );
    let lent = home.lends(&ada, &lantern, &home.id("bea")).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    for library in [&attic, &loft] {
        home.only_sees("ada", &[library]);
        let opened = home.prepares(&bea, &lantern).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
    }
    home.only_sees("ada", &[&cellar]);
    assert_eq!(home.prepares(&bea, &lantern).await.status, 404);
}

#[tokio::test]
async fn the_borrowers_place_and_confirmed_reading_outlast_the_loan() {
    let (home, _north) = Shelves::reaching(connect);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let attic = home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let bea_id = home.id("bea");
    home.only_sees("bea", &[&cellar]);
    let lantern = home.called(&ada, "The Lantern Road").await;
    let lent = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    let edition = home.prepares(&bea, &lantern).await.body["editionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let place = format!("editions/{edition}/progress");
    let saved = Request::builder()
        .method("PUT")
        .uri(format!("/api/v2/{place}"))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &bea)
        .header("WordPerch-Reader", &bea_id)
        .header("Idempotency-Key", "the-borrowed-place")
        .header(header::IF_NONE_MATCH, "*")
        .body(Body::from(json!({ "href": "one.xhtml", "offset": 40 }).to_string()))
        .unwrap();
    let saved = home.house.send(saved).await;
    assert_eq!(saved.status, 200, "{}", saved.body);
    let read = format!("books/{lantern}/read-to-place");
    let counted = home.house.call("POST", &read, &bea, Value::Null).await;
    assert_eq!(counted.status, 200, "{}", counted.body);
    let confirmed = |who: String| -> Vec<(String, i64, i64)> {
        home.house
            .db
            .prepare("SELECT href, start_utf16, end_utf16 FROM confirmed_reading_range WHERE principal_id=? AND edition_id=?")
            .unwrap()
            .query_map([&who, &edition], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let before = confirmed(bea_id.clone());
    assert_ne!(before, []);
    assert_eq!(confirmed(home.id("ada")), []);

    let loans = home
        .house
        .call("GET", &format!("books/{lantern}/loans"), &bea, Value::Null)
        .await;
    let loan = format!("loans/{}", loans.body["borrowed"]["id"].as_str().unwrap());
    assert_eq!(home.house.call("DELETE", &loan, &bea, Value::Null).await.status, 204);
    assert_eq!(home.prepares(&bea, &lantern).await.status, 404);
    assert_eq!(confirmed(bea_id.clone()), before);

    let again = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(again.status, 201, "{}", again.body);
    assert_eq!(home.prepares(&bea, &lantern).await.body["editionId"], edition.as_str());
    let back = home.house.call("GET", &place, &bea, Value::Null).await;
    assert_eq!(back.body["offset"], 40, "{}", back.body);
    let theirs = home.house.call("GET", &place, &ada, Value::Null).await;
    assert_ne!(theirs.body["offset"], 40, "the lender's place is their own");
    assert_eq!(confirmed(bea_id.clone()), before);

    let borrowed = home
        .house
        .call("GET", &format!("books/{lantern}/loans"), &bea, Value::Null)
        .await;
    let loan = format!("loans/{}", borrowed.body["borrowed"]["id"].as_str().unwrap());
    assert_eq!(home.house.call("DELETE", &loan, &bea, Value::Null).await.status, 204);
    home.only_sees("bea", &[&cellar, &attic]);
    assert_eq!(home.prepares(&bea, &lantern).await.body["editionId"], edition.as_str());
    let owned = home.house.call("GET", &place, &bea, Value::Null).await;
    assert_eq!(owned.body["offset"], 40, "the book is their own now: {}", owned.body);
    assert_eq!(confirmed(bea_id), before);
}

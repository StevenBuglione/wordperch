use serde_json::{Value, json};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER, RESTRICTED};

use super::Shelves;
use crate::api::browse::next_in_series;
use crate::api::browse::tests::linked::{bind, connect, sync};
use crate::api::catalog::scheduled;
use crate::api::signed_in::tests::Reply;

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

    pub(super) async fn called(&self, cookie: &str, title: &str) -> String {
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

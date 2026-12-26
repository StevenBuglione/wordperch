use serde_json::{Value, json};
use wordperch_testkit::library::data::RESTRICTED;

use super::Shelves;
use crate::api::browse::tests::linked::{bind, connect};
use crate::api::signed_in::tests::Reply;

impl Shelves {
    async fn lends(&self, cookie: &str, book: &str, to: &str) -> Reply {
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

    async fn called(&self, cookie: &str, title: &str) -> String {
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

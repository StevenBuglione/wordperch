use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::*;
use crate::api::browse::tests::linked;

const LANTERN: &str = "@north/10";
const PAGE: &str = "series/%40north%2F10";
const LIST: &str = "series?covers=3";
const SHELF: &str = "books?series=%40north%2F10&sort=title";

impl Home {
    async fn with_two_readers() -> (Self, FakeKavita) {
        let (home, kavita) = Self::connected().await;
        linked::bind(&home.house, &home.id("bea"), &READER);
        linked::sync(&home.house, &[&home.ada, &home.bea]).await;
        (home, kavita)
    }

    async fn pages(&self, who: &str) -> Vec<Value> {
        let mut pages = Vec::new();
        for path in [LIST, PAGE, SHELF, "search?q=Lantern", "authors?covers=3", "home"] {
            pages.push(self.get(who, path).await);
        }
        pages
    }

    async fn finishes(&self, who: &str, book: &str) {
        let path = format!("me/books/{book}/marks");
        let done = self.ask(who, "PUT", &path, json!({ "finished": true })).await;
        assert!(
            (200..300).contains(&done.status),
            "{path}: {} {}",
            done.status,
            done.body
        );
    }

    async fn in_the_list(&self, who: &str) -> Option<Value> {
        let list = self.get(who, LIST).await;
        let rows = list["series"].as_array().unwrap();
        rows.iter().find(|row| row["id"] == LANTERN).cloned()
    }

    async fn numbers(&self, who: &str) -> Vec<Option<f64>> {
        let page = self.get(who, PAGE).await;
        let books = page["books"].as_array().unwrap();
        books.iter().map(|book| book["number"].as_f64()).collect()
    }
}

fn volume_of_the_lantern(title: &str, number: &str) -> Vec<u8> {
    volume(title, "Mara Quill", Some(("The Lantern", number)), "")
}

#[tokio::test]
async fn a_placed_book_counts_in_the_series_for_the_person_who_has_it() {
    let (home, _kavita) = Home::with_two_readers().await;
    let before = [home.pages(&home.ada).await, home.pages(&home.bea).await];
    let fourth = home
        .alone(&home.bea, &volume_of_the_lantern("The Fourth Lamp", "4"))
        .await;
    let fourth = home.fitted(&home.bea, &fourth).await;
    let id = text(&fourth["book"], "id").to_owned();
    assert_eq!(fourth["fitted"]["changes"][0]["series"]["id"], LANTERN, "{fourth}");

    assert_eq!(home.numbers(&home.bea).await, [Some(1.0), Some(2.0), Some(4.0)]);
    let page = home.get(&home.bea, PAGE).await;
    assert_eq!((&page["name"], &page["missing"]), (&json!("The Lantern"), &json!([3])));
    assert_eq!(page["books"][2]["id"], id.as_str());
    let row = home.in_the_list(&home.bea).await.unwrap();
    assert_eq!((&row["books"], &row["missing"]), (&json!(3), &json!([3])));
    let covers = row["covers"].as_array().unwrap();
    assert!(covers.iter().any(|cover| cover["id"] == id.as_str()), "{row}");
    assert_eq!(home.get(&home.bea, SHELF).await["books"].as_array().unwrap().len(), 3);
    let own = home.get(&home.bea, &format!("books/{id}/detail")).await;
    assert_eq!(
        (&own["series"]["id"], &own["series"]["name"]),
        (&json!(LANTERN), &json!("The Lantern"))
    );
    assert_eq!(own["series"]["books"].as_array().unwrap().len(), 3);

    assert_eq!(home.pages(&home.ada).await, before[0], "nothing changes for the admin");
    let path = format!("{PATH}/{}/undo", text(&fourth, "id"));
    assert_eq!(home.ask(&home.bea, "POST", &path, Value::Null).await.status, 200);
    assert_eq!(home.numbers(&home.bea).await, [Some(1.0), Some(2.0)]);
    assert_eq!(home.in_the_list(&home.bea).await.unwrap()["books"], 2);
}

#[tokio::test]
async fn a_shared_book_is_placed_only_for_those_who_see_the_series() {
    let (home, _kavita) = Home::with_two_readers().await;
    let third = home
        .add(&home.ada, "third.epub", &volume_of_the_lantern("The Third Lamp", "3"))
        .await;
    assert_eq!(third["audience"], "everyone");
    let id = text(&third["book"], "id").to_owned();
    for who in [&home.ada, &home.bea] {
        assert_eq!(home.numbers(who).await, [Some(1.0), Some(2.0), Some(3.0)]);
    }
    let own = home.get(&home.carl, &format!("books/{id}/detail")).await;
    assert_eq!(own["series"], Value::Null, "{own}");
    assert_eq!(home.in_the_list(&home.carl).await, None);
    assert_eq!(home.ask(&home.carl, "GET", PAGE, Value::Null).await.status, 404);
    for page in ["books", "series?covers=3", "home", "search?q=Third"] {
        let page = home.get(&home.carl, page).await.to_string();
        assert!(!page.contains("north"), "{page}");
    }
}

#[tokio::test]
async fn the_next_book_can_be_a_placed_one_and_never_someone_elses() {
    let (home, _kavita) = Home::with_two_readers().await;
    home.alone(&home.bea, &volume_of_the_lantern("The Third Lamp", "3"))
        .await;
    for who in [&home.ada, &home.bea] {
        for book in home.get(who, PAGE).await["books"].as_array().unwrap() {
            if book["number"].as_f64() != Some(3.0) {
                home.finishes(who, text(book, "id")).await;
            }
        }
    }
    let hers = home.get(&home.bea, PAGE).await;
    assert_eq!(hers["next"], hers["books"][2]["id"], "{hers}");
    assert_eq!(home.in_the_list(&home.bea).await.unwrap()["status"], "reading");
    assert_eq!(home.get(&home.ada, PAGE).await["next"], Value::Null);
    assert_eq!(home.in_the_list(&home.ada).await.unwrap()["status"], "finished");
}

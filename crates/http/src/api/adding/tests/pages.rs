use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::*;
use crate::api::browse::tests::linked;

const LANTERN: &str = "@north/10";
const PAGE: &str = "series/%40north%2F10";
const LIST: &str = "series?covers=3";
const SHELF: &str = "books?series=%40north%2F10&sort=title";

const FILLED_WHEN_PREPARED: [&str; 6] = ["editionId", "chapters", "minutesLeft", "minutes", "wordsLeft", "words"];

fn before_preparing(mut page: Value) -> Value {
    match &mut page {
        Value::Object(fields) => {
            fields.retain(|name, _| !FILLED_WHEN_PREPARED.contains(&name.as_str()));
            for value in fields.values_mut() {
                *value = before_preparing(value.take());
            }
        }
        Value::Array(items) => {
            for value in items {
                *value = before_preparing(value.take());
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    page
}

impl Home {
    async fn with_two_readers() -> (Self, FakeKavita) {
        let (home, kavita) = Self::connected().await;
        linked::bind(&home.house, &home.id("bea"), &READER);
        linked::sync(&home.house, &[&home.ada, &home.bea]).await;
        (home, kavita)
    }

    async fn pages(&self, who: &str) -> Vec<Value> {
        let mut pages = Vec::new();
        for path in [LIST, PAGE, SHELF, "search?query=Lantern", "authors?covers=3", "home"] {
            pages.push(before_preparing(self.get(who, path).await));
        }
        pages
    }

    pub(super) async fn finishes(&self, who: &str, book: &str) {
        let path = format!("me/books/{book}/marks");
        let done = self.ask(who, "PUT", &path, json!({ "finished": true })).await;
        assert!(
            (200..300).contains(&done.status),
            "{path}: {} {}",
            done.status,
            done.body
        );
    }

    async fn finishes_the_librarys(&self, who: &str) {
        let page = self.get(who, PAGE).await;
        let books = page["books"].as_array().unwrap().iter();
        for book in books.filter(|book| book["number"].as_f64() != Some(3.0)) {
            self.finishes(who, text(book, "id")).await;
        }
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
    for page in ["books", "series?covers=3", "home", "search?query=Third"] {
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
        home.finishes_the_librarys(who).await;
    }
    let hers = home.get(&home.bea, PAGE).await;
    assert_eq!(hers["next"], hers["books"][2]["id"], "{hers}");
    assert_eq!(home.in_the_list(&home.bea).await.unwrap()["status"], "reading");
    assert_eq!(home.get(&home.ada, PAGE).await["next"], Value::Null);
    assert_eq!(home.in_the_list(&home.ada).await.unwrap()["status"], "finished");
}

impl Home {
    async fn authors_named(&self, who: &str, name: &str) -> Vec<Value> {
        let list = self.get(who, "authors?covers=3").await;
        let rows = list["authors"].as_array().unwrap();
        rows.iter().filter(|row| row["name"] == name).cloned().collect()
    }

    async fn page_of(&self, who: &str, author: &Value) -> Value {
        let id = text(author, "id").replace('@', "%40").replace('/', "%2F");
        self.get(who, &format!("authors/{id}")).await
    }
}

fn by(author: &str, title: &str) -> Vec<u8> {
    volume(title, author, None, "")
}

#[tokio::test]
async fn an_added_book_counts_for_the_librarys_author_for_the_person_who_has_it() {
    let (home, _kavita) = Home::with_two_readers().await;
    let before = [home.pages(&home.ada).await, home.pages(&home.bea).await];
    let [known] = home.authors_named(&home.bea, "Mara Quill").await.try_into().unwrap();
    let same = home.alone(&home.bea, &by("Mara Quill", "The Paper Boat")).await;
    let turned = home.alone(&home.bea, &by("Mara QUILL", "The Salt Road")).await;
    let turned = home.fitted(&home.bea, &turned).await;

    let [shown] = home.authors_named(&home.bea, "Mara Quill").await.try_into().unwrap();
    assert_eq!(shown["id"], known["id"]);
    assert_eq!(shown["books"].as_i64(), known["books"].as_i64().map(|books| books + 2));
    assert_eq!(shown["series"], known["series"]);
    let page = home.page_of(&home.bea, &shown).await.to_string();
    for item in [&same, &turned] {
        let id = text(&item["book"], "id");
        assert!(page.contains(id), "{page}");
        let detail = home.get(&home.bea, &format!("books/{id}/detail")).await;
        assert_eq!(detail["book"]["authors"][0]["id"], known["id"], "{detail}");
    }
    let found = home.get(&home.bea, "search?query=Quill").await;
    let people = found["authors"].as_array().unwrap();
    assert_eq!(
        people.iter().filter(|row| row["name"] == "Mara Quill").count(),
        1,
        "{found}"
    );
    assert_eq!(home.pages(&home.ada).await, before[0], "nothing changes for the admin");

    let path = format!("{PATH}/{}/undo", text(&turned, "id"));
    assert_eq!(home.ask(&home.bea, "POST", &path, Value::Null).await.status, 200);
    let [shown] = home.authors_named(&home.bea, "Mara Quill").await.try_into().unwrap();
    assert_eq!(shown["books"].as_i64(), known["books"].as_i64().map(|books| books + 1));
    assert_eq!(home.authors_named(&home.bea, "Mara QUILL").await.len(), 1);
}

#[tokio::test]
async fn a_shared_book_keeps_its_own_author_for_those_who_do_not_see_the_library() {
    let (home, _kavita) = Home::with_two_readers().await;
    let boat = home
        .add(&home.ada, "boat.epub", &by("Mara Quill", "The Paper Boat"))
        .await;
    let id = text(&boat["book"], "id").to_owned();
    for who in [&home.ada, &home.bea] {
        let [author] = home.authors_named(who, "Mara Quill").await.try_into().unwrap();
        assert!(home.page_of(who, &author).await.to_string().contains(&id));
    }
    let [own] = home.authors_named(&home.carl, "Mara Quill").await.try_into().unwrap();
    assert_eq!(own["books"], 1);
    let detail = home.get(&home.carl, &format!("books/{id}/detail")).await;
    assert_eq!(detail["book"]["authors"][0]["id"], own["id"]);
    for page in ["authors?covers=3", "home", "search?query=Quill"] {
        let page = home.get(&home.carl, page).await.to_string();
        assert!(!page.contains("north"), "{page}");
    }
}

#[tokio::test]
async fn a_placed_book_stands_among_its_series_on_the_authors_page() {
    let (home, _kavita) = Home::with_two_readers().await;
    home.alone(&home.bea, &by("Mara Quill", "A Paper Boat")).await;
    home.alone(&home.bea, &volume_of_the_lantern("Zenith", "1.5")).await;
    let [author] = home.authors_named(&home.bea, "Mara Quill").await.try_into().unwrap();
    let page = home.page_of(&home.bea, &author).await;
    let titles: Vec<&str> = page["books"]
        .as_array()
        .unwrap()
        .iter()
        .map(|book| text(book, "title"))
        .collect();
    let at = |title: &str| titles.iter().position(|known| *known == title).unwrap();
    assert_eq!(at("Zenith"), at("The Lantern") + 1, "{titles:?}");
    assert_eq!(at("The Iron Key"), at("Zenith") + 1, "{titles:?}");
    assert!(at("A Paper Boat") > at("The Iron Key"), "{titles:?}");
}

#[tokio::test]
async fn home_offers_added_books_by_an_author_finished_in_the_library() {
    let (home, _kavita) = Home::with_two_readers().await;
    let mut added = Vec::new();
    for title in ["A Paper Boat", "The Salt Road", "Under the Weir"] {
        let item = home.alone(&home.bea, &by("Mara Quill", title)).await;
        added.push(text(&item["book"], "id").to_owned());
    }
    let shelf = home.get(&home.bea, PAGE).await;
    home.finishes(&home.bea, text(&shelf["books"][0], "id")).await;
    let page = home.get(&home.bea, "home").await;
    let rows = page["shelves"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|row| row["id"] == "authors")
        .unwrap_or_else(|| panic!("{page}"));
    let mut offered: Vec<&str> = row["books"]
        .as_array()
        .unwrap()
        .iter()
        .map(|book| text(book, "id"))
        .collect();
    offered.sort_unstable();
    added.sort_unstable();
    assert_eq!(offered, added);
}

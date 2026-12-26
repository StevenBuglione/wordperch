use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::*;
use crate::api::browse::tests::linked;

const SERIES: &str = "series/%40north%2F10";
const LISTS: [&str; 7] = [
    "books",
    "series",
    "authors",
    "search?query=Iron",
    "search?query=Quill",
    "home",
    SERIES,
];

impl Home {
    pub(super) async fn fitted(&self, who: &str, item: &Value) -> Value {
        let path = format!("{PATH}/{}", text(item, "id"));
        for _ in 0..200 {
            let item = self.get(who, &path).await;
            if item["fitted"].is_object() {
                return item;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{item} was not fitted in");
    }

    async fn found(&self, who: &str, words: &str) -> usize {
        let found = self.get(who, &format!("books?query={words}")).await;
        found["books"].as_array().unwrap().len()
    }

    pub(super) async fn alone(&self, who: &str, bytes: &[u8]) -> Value {
        let item = self.add(who, "own.epub", bytes).await;
        assert_eq!(item["state"], "added", "{item}");
        let own = self.show(who, &item, "private").await;
        assert_eq!((own.status, &own.body["audience"]), (200, &json!("private")));
        own.body
    }

    async fn lists(&self, who: &str) -> Vec<(&'static str, Value)> {
        let mut seen = Vec::new();
        for path in LISTS {
            seen.push((path, self.ask(who, "GET", path, Value::Null).await.body));
        }
        seen
    }

    async fn never_says(&self, who: &str, foreign: &[&str]) {
        for (path, body) in self.lists(who).await {
            let body = body.to_string();
            let told = foreign.iter().find(|word| body.contains(**word));
            assert_eq!(told, None, "{path}: {body}");
        }
    }

    async fn has_no(&self, who: &str, item: &Value) {
        let path = format!("{PATH}/{}", text(item, "id"));
        for (method, rest) in [("GET", ""), ("GET", "/details"), ("POST", "/undo"), ("DELETE", "")] {
            let reply = self.ask(who, method, &format!("{path}{rest}"), Value::Null).await;
            assert_eq!(reply.status, 404, "{method} {rest}: {}", reply.body);
        }
    }

    async fn opens_for_one(&self, own: &Own<'_>) {
        let page = format!("editions/{}/markup?href=one.xhtml", own.edition);
        for who in [&self.ada, &self.bea, &self.carl] {
            let expected = if who == own.who { 200 } else { 404 };
            assert_eq!(self.ask(who, "GET", &page, Value::Null).await.status, expected);
        }
    }

    async fn keeps(&self, own: &Own<'_>) {
        let now = self.fitted(own.who, &own.item).await;
        assert_eq!((&now["state"], &now["audience"]), (&json!("added"), &json!("private")));
        assert_eq!(self.found(own.who, "iron").await, 1);
        assert_eq!(self.file_of(own.who, &own.edition).await, own.file);
        for book in [&own.item["book"], &now["book"]] {
            self.opens(own.who, text(book, "id")).await;
        }
        self.opens_for_one(own).await;
    }

    async fn lengths(&self, who: &str) -> Vec<(&'static str, Vec<Option<usize>>)> {
        let count = |body: &Value| ["books", "series", "authors"].map(|list| body[list].as_array().map(Vec::len));
        let lists = self.lists(who).await;
        lists.iter().map(|(path, body)| (*path, count(body).to_vec())).collect()
    }
}

pub(super) fn lamp(title: &str, author: &str, number: &str, whose: &str) -> Vec<u8> {
    let more = format!("<dc:description>{whose}</dc:description>");
    volume(title, author, Some(("The Lantern", number)), &more)
}

fn joined(item: &Value) -> bool {
    let changes = item["fitted"]["changes"].as_array().cloned().unwrap_or_default();
    changes.iter().any(|change| change["kind"] == "edition")
}

#[tokio::test]
async fn a_book_the_library_reports_later_is_not_there_twice() {
    let (home, _kavita) = Home::connected().await;
    let ada = home.ada.as_str();
    let before = home.alone(ada, &lamp("The Iron Key", "Quill, Mara", "2", "")).await;
    let path = format!("{PATH}/{}", text(&before, "id"));
    assert_eq!(before["fitted"], Value::Null, "{before}");
    linked::sync(&home.house, &[ada]).await;
    let after = home.fitted(ada, &before).await;
    assert!(joined(&after), "{after}");
    assert_ne!(after["book"]["id"], before["book"]["id"]);
    assert_eq!(home.found(ada, "iron").await, 1);
    let page = home.get(ada, SERIES).await;
    assert_eq!(page["books"].as_array().unwrap().len(), 2, "{page}");

    linked::sync(&home.house, &[ada]).await;
    assert_eq!(home.get(ada, &path).await, after, "another sync changes nothing");
    let undone = home.ask(ada, "POST", &format!("{path}/undo"), Value::Null).await;
    assert_eq!(undone.body["book"]["id"], before["book"]["id"], "{}", undone.body);
    linked::sync(&home.house, &[ada]).await;
    let still = home.get(ada, &path).await;
    assert_eq!(still["fitted"], Value::Null, "an undone placement stays undone");
    assert_eq!(still["book"]["id"], before["book"]["id"]);
}

#[tokio::test]
async fn a_series_the_library_reports_later_takes_the_book_in() {
    let (home, _kavita) = Home::connected().await;
    let ada = home.ada.as_str();
    let third = home.alone(ada, &lamp("The Third Lamp", "Mara Quill", "3", "")).await;
    linked::sync(&home.house, &[ada]).await;
    let item = home.fitted(ada, &third).await;
    assert_eq!(item["book"]["series"]["id"], "@north/10", "{item}");
    assert_eq!(item["fitted"]["missing"], json!([]), "{item}");
    assert_eq!(home.found(ada, "third").await, 1);
}

async fn with_a_shared_key() -> (Home, FakeKavita, Value) {
    let (home, kavita) = Home::connected().await;
    linked::bind(&home.house, &home.id("bea"), &READER);
    let bytes = lamp("The Iron Key", "Mara Quill", "2", "for all");
    let shared = home.add(&home.ada, "key.epub", &bytes).await;
    assert_eq!(shared["audience"], "everyone");
    (home, kavita, shared)
}

async fn reported_later(home: &Home, shared: &Value) -> Value {
    linked::sync(&home.house, &[&home.ada, &home.bea]).await;
    let shared = home.fitted(&home.ada, shared).await;
    assert!(joined(&shared), "{shared}");
    shared
}

#[tokio::test]
async fn private_copies_change_nothing_for_others_when_the_library_reports_the_book_later() {
    let (home, _kavita, shared) = with_a_shared_key().await;
    let (plain, _other, alone) = with_a_shared_key().await;
    let key = |whose| lamp("The Iron Key", "Mara Quill", "2", whose);
    let hers = home.alone(&home.bea, &key("beas own words")).await;
    let his = home.alone(&home.carl, &key("carls own words")).await;
    for (who, item) in [(&home.bea, &hers), (&home.carl, &his)] {
        assert!(joined(&home.fitted(who, item).await));
    }
    let unsure = lamp("Harbour Lights", "M. Quill", "9", "beas question");
    let unsure = home.alone(&home.bea, &unsure).await;
    assert!(unsure["question"].is_object(), "{unsure}");
    reported_later(&home, &shared).await;
    reported_later(&plain, &alone).await;

    home.never_says(&home.ada, &["beas", "carls", "Harbour"]).await;
    home.never_says(&home.bea, &["carls"]).await;
    home.never_says(&home.carl, &["beas", "Harbour"]).await;
    for who in [&home.ada, &home.bea, &home.carl] {
        assert_eq!(home.found(who, "iron").await, 1);
    }
    assert_eq!(
        home.lengths(&home.ada).await,
        plain.lengths(&plain.ada).await,
        "the admin's lists are as long as without the private copies"
    );

    for (who, own) in [(&home.bea, 2), (&home.carl, 1)] {
        assert_eq!(home.get(who, PATH).await["items"].as_array().unwrap().len(), own);
    }
    for (who, item) in [(&home.bea, &his), (&home.carl, &hers), (&home.carl, &unsure)] {
        home.has_no(who, item).await;
    }
    let still = home.get(&home.bea, &format!("{PATH}/{}", text(&unsure, "id"))).await;
    assert_eq!(still["question"], unsure["question"], "her question stays hers");
}

struct Own<'a> {
    who: &'a str,
    item: Value,
    edition: String,
    file: String,
}

async fn a_private_key<'a>(home: &'a Home, name: &str, who: &'a str, whose: &str) -> Own<'a> {
    let bytes = lamp("The Iron Key", "Mara Quill", "2", whose);
    let item = home.alone(who, &bytes).await;
    let item = home.fitted(who, &item).await;
    assert!(joined(&item), "{item}");
    home.permit(name, true, false, Some(r#"["somewhere-else"]"#));
    let edition = home.opens(who, text(&item["book"], "id")).await;
    let file = digest(&bytes);
    assert_eq!(home.file_of(who, &edition).await, file, "it is their own file");
    Own {
        who,
        item,
        edition,
        file,
    }
}

#[tokio::test]
async fn removing_the_shared_copy_after_a_later_sync_leaves_the_private_ones_alone() {
    let (home, _kavita, shared) = with_a_shared_key().await;
    let hers = a_private_key(&home, "bea", &home.bea, "beas own words").await;
    let his = a_private_key(&home, "carl", &home.carl, "carls own words").await;
    let book = text(&hers.item["book"], "id").to_owned();
    home.reads(&book).await;
    let place = home
        .get(&home.bea, &format!("editions/{}/progress", hers.edition))
        .await;
    assert!(place.to_string().contains("40"), "{place}");
    for name in ["bea", "carl"] {
        home.permit(name, true, false, None);
    }
    let shared = reported_later(&home, &shared).await;

    let id = text(&shared["book"], "id");
    let (page, path) = (format!("books/{id}/detail"), format!("admin/shared-books/{id}"));
    assert_eq!(home.get(&home.ada, &page).await["shared"], true);
    assert_eq!(home.get(&home.bea, &page).await["shared"], Value::Null);
    for (who, method) in [
        (&home.ada, "GET"),
        (&home.ada, "DELETE"),
        (&home.bea, "GET"),
        (&home.bea, "DELETE"),
    ] {
        assert_eq!(home.ask(who, method, &path, Value::Null).await.status, 403);
    }
    let opened = format!("{}; {}", home.ada, home.house.owner);
    assert_eq!(home.get(&opened, &path).await["stays"], true);
    assert_eq!(home.ask(&opened, "DELETE", &path, Value::Null).await.status, 204);
    assert_eq!(home.get(&home.ada, &page).await["shared"], Value::Null);
    for _ in 0..2 {
        linked::sync(&home.house, &[&home.ada, &home.bea]).await;
        home.keeps(&hers).await;
        home.keeps(&his).await;
        assert_eq!(home.quotes(&home.bea, &book).await, 1, "her note stays");
        let still = home
            .get(&home.bea, &format!("editions/{}/progress", hers.edition))
            .await;
        assert_eq!(still, place, "her place stays");
        assert_eq!(home.found(&home.ada, "iron").await, 1, "the library's own book stays");
    }
}

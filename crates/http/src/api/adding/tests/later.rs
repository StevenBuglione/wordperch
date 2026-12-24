use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::*;
use crate::api::browse::tests::linked;

const SERIES: &str = "series/%40north%2F10";
const LISTS: [&str; 7] = [
    "books",
    "series",
    "authors",
    "search?q=Iron",
    "search?q=Quill",
    "home",
    SERIES,
];

impl Home {
    async fn fitted(&self, who: &str, item: &Value) -> Value {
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

    async fn alone(&self, who: &str, bytes: &[u8]) -> Value {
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

    async fn lengths(&self, who: &str) -> Vec<(&'static str, Vec<Option<usize>>)> {
        let count = |body: &Value| ["books", "series", "authors"].map(|list| body[list].as_array().map(Vec::len));
        let lists = self.lists(who).await;
        lists.iter().map(|(path, body)| (*path, count(body).to_vec())).collect()
    }
}

fn lamp(title: &str, author: &str, number: &str, whose: &str) -> Vec<u8> {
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

    for (who, foreign) in [
        (&home.ada, vec!["beas", "carls", "Harbour"]),
        (&home.bea, vec!["carls"]),
        (&home.carl, vec!["beas", "Harbour"]),
    ] {
        for (path, body) in home.lists(who).await {
            for word in &foreign {
                assert!(!body.to_string().contains(word), "{path} says {word}: {body}");
            }
        }
        assert_eq!(home.found(who, "iron").await, 1);
    }
    assert_eq!(
        home.lengths(&home.ada).await,
        plain.lengths(&plain.ada).await,
        "the admin's lists are as long as without the private copies"
    );

    let mine = [(&home.bea, vec![&hers, &unsure]), (&home.carl, vec![&his])];
    for (at, (who, own)) in mine.iter().enumerate() {
        let listed = home.get(who, PATH).await;
        assert_eq!(listed["items"].as_array().unwrap().len(), own.len());
        for item in mine
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != at)
            .flat_map(|(_, (_, theirs))| theirs)
        {
            for path in ["", "/details"] {
                let path = format!("{PATH}/{}{path}", text(item, "id"));
                assert_eq!(home.ask(who, "GET", &path, Value::Null).await.status, 404);
            }
            for (method, path) in [("POST", "undo"), ("DELETE", "")] {
                let path = format!("{PATH}/{}/{path}", text(item, "id"));
                let path = path.trim_end_matches('/');
                assert_eq!(home.ask(who, method, path, Value::Null).await.status, 404);
            }
        }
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

    let path = format!("admin/shared-books/{}", text(&shared["book"], "id"));
    assert_eq!(home.get(&home.ada, &path).await["stays"], true);
    assert_eq!(home.ask(&home.bea, "DELETE", &path, Value::Null).await.status, 403);
    assert_eq!(home.ask(&home.ada, "DELETE", &path, Value::Null).await.status, 204);
    for _ in 0..2 {
        linked::sync(&home.house, &[&home.ada, &home.bea]).await;
        for own in [&hers, &his] {
            let now = home.fitted(own.who, &own.item).await;
            assert_eq!((&now["state"], &now["audience"]), (&json!("added"), &json!("private")));
            assert_eq!(home.found(own.who, "iron").await, 1);
            assert_eq!(home.file_of(own.who, &own.edition).await, own.file);
            for book in [&own.item["book"], &now["book"]] {
                home.opens(own.who, text(book, "id")).await;
            }
            for other in [&home.ada, &home.bea, &home.carl] {
                let page = format!("editions/{}/markup?href=one.xhtml", own.edition);
                let expected = if other == own.who { 200 } else { 404 };
                assert_eq!(home.ask(other, "GET", &page, Value::Null).await.status, expected);
            }
        }
        assert_eq!(home.quotes(&home.bea, &book).await, 1, "her note stays");
        let still = home
            .get(&home.bea, &format!("editions/{}/progress", hers.edition))
            .await;
        assert_eq!(still, place, "her place stays");
        assert_eq!(home.found(&home.ada, "iron").await, 1, "the library's own book stays");
    }
}

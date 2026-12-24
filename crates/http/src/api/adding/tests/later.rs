use super::*;
use crate::api::browse::tests::linked::Linked;

const SERIES: &str = "series/%40north%2F10";

struct Shelf {
    linked: Linked,
}

impl Shelf {
    async fn get(&self, path: &str) -> Value {
        let reply = self
            .linked
            .house
            .call("GET", path, &self.linked.cookie, Value::Null)
            .await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    async fn add(&self, title: &str, author: &str, number: &str) -> String {
        let bytes = volume(title, author, Some(("The Lantern", number)), "");
        let (house, cookie) = (&self.linked.house, &self.linked.cookie);
        let input = json!({ "key": format!("later-{number}-file"), "name": "a.epub", "bytes": bytes.len(), "audience": "private" });
        let announced = house.call("POST", PATH, cookie, input).await;
        assert_eq!(announced.status, 200, "{}", announced.body);
        let id = text(&announced.body, "id").to_owned();
        let sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/{PATH}/{id}/file?from=0"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::COOKIE, cookie)
            .body(Body::from(bytes))
            .unwrap();
        assert_eq!(house.send(sent).await.status, 200);
        for _ in 0..200 {
            if self.item(&id).await["state"] == "added" {
                return id;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{title} was not added");
    }

    async fn item(&self, id: &str) -> Value {
        self.get(&format!("{PATH}/{id}")).await
    }

    async fn fitted(&self, id: &str) -> Value {
        for _ in 0..200 {
            let item = self.item(id).await;
            if item["fitted"].is_object() {
                return item;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{id} was not fitted in");
    }

    async fn found(&self, words: &str) -> usize {
        self.get(&format!("books?query={words}")).await["books"]
            .as_array()
            .unwrap()
            .len()
    }
}

#[tokio::test]
async fn a_book_the_library_reports_later_is_not_there_twice() {
    let shelf = Shelf {
        linked: Linked::new().await,
    };
    let id = shelf.add("The Iron Key", "Quill, Mara", "2").await;
    let before = shelf.item(&id).await;
    assert_eq!(before["fitted"], Value::Null, "{before}");
    shelf.linked.sync().await;
    let after = shelf.fitted(&id).await;
    let kinds = |item: &Value| {
        let changes = item["fitted"]["changes"].as_array().cloned().unwrap_or_default();
        changes
            .iter()
            .map(|change| text(change, "kind").to_owned())
            .collect::<Vec<_>>()
    };
    assert!(kinds(&after).contains(&"edition".to_owned()), "{after}");
    assert_ne!(after["book"]["id"], before["book"]["id"]);
    assert_eq!(shelf.found("iron").await, 1);
    let page = shelf.get(SERIES).await;
    assert_eq!(page["books"].as_array().unwrap().len(), 2, "{page}");

    shelf.linked.sync().await;
    assert_eq!(shelf.item(&id).await, after, "another sync changes nothing");
    let (house, cookie) = (&shelf.linked.house, &shelf.linked.cookie);
    let undone = house
        .call("POST", &format!("{PATH}/{id}/undo"), cookie, Value::Null)
        .await;
    assert_eq!(undone.body["book"]["id"], before["book"]["id"], "{}", undone.body);
    shelf.linked.sync().await;
    assert_eq!(
        shelf.item(&id).await["fitted"],
        Value::Null,
        "an undone placement stays undone"
    );
}

#[tokio::test]
async fn a_series_the_library_reports_later_takes_the_book_in() {
    let shelf = Shelf {
        linked: Linked::new().await,
    };
    let id = shelf.add("The Third Lamp", "Mara Quill", "3").await;
    shelf.linked.sync().await;
    let item = shelf.fitted(&id).await;
    assert_eq!(item["book"]["series"]["id"], "@north/10", "{item}");
    assert_eq!(item["fitted"]["missing"], json!([]), "{item}");
    assert_eq!(shelf.found("third").await, 1);
}

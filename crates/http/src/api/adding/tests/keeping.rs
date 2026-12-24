use super::*;
use crate::api::adding::tidy;

impl Home {
    async fn edit(&self, who: &str, item: &Value, field: &str, value: Value) -> Reply {
        let path = format!("{PATH}/{}/details/{field}", text(item, "id"));
        self.ask(who, "PUT", &path, json!({ "value": value })).await
    }

    async fn remove(&self, who: &str, item: &Value) {
        let path = format!("{PATH}/{}", text(item, "id"));
        assert_eq!(self.ask(who, "DELETE", &path, Value::Null).await.status, 204);
    }
}

fn field<'a>(details: &'a Value, name: &str) -> &'a Value {
    details["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["field"] == name)
        .unwrap_or(&Value::Null)
}

#[tokio::test]
async fn an_edit_stays_on_top_and_can_be_taken_back() {
    let home = Home::new().await;
    let isbn = "<dc:identifier>urn:isbn:9780306406157</dc:identifier>";
    let bytes = volume("The Lantern Road", "Ellison, Mara", Some(("The River Gate", "3")), isbn);
    let item = home.add(&home.bea, "road.epub", &bytes).await;
    let details = home
        .get(&home.bea, &format!("{PATH}/{}/details", text(&item, "id")))
        .await;
    assert_eq!(
        field(&details, "title"),
        &json!({ "field": "title", "value": "The Lantern Road", "source": { "kind": "file" }, "editable": true })
    );
    assert_eq!(details["identifiers"][0]["value"], "9780306406157");

    let edited = home.edit(&home.bea, &item, "title", json!("The Lamp Road")).await;
    assert_eq!(edited.status, 200, "{}", edited.body);
    assert_eq!(
        field(&edited.body, "title")["source"],
        json!({ "kind": "person", "you": true })
    );
    assert_eq!(home.titles(&home.bea).await, ["The Lamp Road"]);
    let none = home.edit(&home.bea, &item, "number", Value::Null).await;
    assert_eq!(field(&none.body, "number").get("value"), Some(&Value::Null));
    for (name, value) in [("title", json!("")), ("number", json!("three")), ("shelf", json!("x"))] {
        assert_eq!(home.edit(&home.bea, &item, name, value).await.status, 422, "{name}");
    }

    let path = format!("{PATH}/{}/details", text(&item, "id"));
    let another =
        "UPDATE book_edit SET edited_by=(SELECT principal_id FROM reader_account WHERE principal_id<>edited_by)";
    home.house.db.execute(another, []).unwrap();
    let theirs = home.get(&home.bea, &path).await;
    assert_eq!(field(&theirs, "title")["source"], json!({ "kind": "person" }));

    let path = format!("{PATH}/{}/details/title", text(&item, "id"));
    let back = home.ask(&home.bea, "DELETE", &path, Value::Null).await;
    assert_eq!(field(&back.body, "title")["value"], "The Lantern Road");
    assert_eq!(home.titles(&home.bea).await, ["The Lantern Road"]);
}

#[tokio::test]
async fn a_shared_books_details_need_the_right_to_edit_them() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.show(&home.bea, &item, "everyone").await;
    home.permit("bea", true, false, None);
    let refused = home.edit(&home.bea, &item, "title", json!("Mine")).await;
    assert_eq!(
        (refused.status, &refused.body["code"]),
        (403, &json!("permission_denied"))
    );
    let details = home
        .get(&home.bea, &format!("{PATH}/{}/details", text(&item, "id")))
        .await;
    assert_eq!(field(&details, "title")["editable"], json!(false));
}

#[tokio::test]
async fn a_removed_book_added_again_is_the_same_book() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    home.edit(&home.bea, &item, "title", json!("The Lamp Road")).await;
    home.remove(&home.bea, &item).await;
    assert_eq!(home.titles(&home.bea).await, Vec::<String>::new());
    assert_eq!(home.get(&home.bea, PATH).await["items"], json!([]));
    let again = home.add(&home.bea, "road.epub", &lantern()).await;
    assert_eq!(again["state"], "added", "{again}");
    assert_eq!(again["book"]["id"], item["book"]["id"]);
    assert_eq!(home.titles(&home.bea).await, ["The Lamp Road"]);
}

#[tokio::test]
async fn a_removed_books_file_goes_a_day_later_unless_someone_has_it() {
    let home = Home::new().await;
    let hers = home.add(&home.bea, "road.epub", &lantern()).await;
    let his = home.add(&home.carl, "road.epub", &lantern()).await;
    assert_eq!(home.originals(), 1);
    home.remove(&home.bea, &hers).await;
    let due = "UPDATE added_leftover SET due_at=0";
    home.house.db.execute(due, []).unwrap();
    tidy(&home.house.server).await;
    assert_eq!(home.originals(), 1, "carl still reads it");
    home.remove(&home.carl, &his).await;
    tidy(&home.house.server).await;
    assert_eq!(home.originals(), 1, "a day to change one's mind");
    home.house.db.execute(due, []).unwrap();
    for who in [&home.bea, &home.carl] {
        assert_eq!(home.titles(who).await, Vec::<String>::new());
    }
    tidy(&home.house.server).await;
    assert_eq!(home.originals(), 0);
}

#[tokio::test]
async fn added_files_never_make_room_for_the_offline_cache() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let prepared = format!("books/{}/prepare", text(&item["book"], "id"));
    home.ask(&home.bea, "POST", &prepared, json!({})).await;
    home.house
        .db
        .execute(
            "INSERT OR REPLACE INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,9000000000000,0,NULL)",
            [digest(&lantern())],
        )
        .unwrap();
    crate::api::prepare::evict(&home.house.server, None).await;
    assert_eq!(home.originals(), 1);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM offline_original WHERE evicted_at IS NOT NULL"),
        0
    );
}

#[tokio::test]
async fn erasing_ones_records_takes_the_private_books_and_leaves_the_shared_ones() {
    let home = Home::new().await;
    let shared = home.add(&home.bea, "road.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    let diary = volume("A Diary", "Bea", None, "");
    let own = home.add(&home.bea, "diary.epub", &diary).await;
    home.ask(
        &home.bea,
        "POST",
        &format!("books/{}/prepare", text(&own["book"], "id")),
        json!({}),
    )
    .await;
    home.announce(&home.bea, "open.epub", b"0123").await;
    let gone = home.ask(&home.bea, "DELETE", "me", json!({})).await;
    assert!(matches!(gone.status, 200 | 204), "{} {}", gone.status, gone.body);
    assert_eq!(home.originals(), 1);
    assert_eq!(home.house.count("SELECT count(*) FROM added_book"), 0);
    assert_eq!(home.house.count("SELECT count(*) FROM added_library WHERE shared=0"), 0);
    assert_eq!(home.house.count("SELECT count(*) FROM folder_entry"), 1);
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM catalog_book WHERE title='A Diary'"),
        0
    );
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM reading_resource WHERE text LIKE '%Diary%'"),
        0
    );
    assert_eq!(home.titles(&home.carl).await, ["The Lantern Road"]);
}

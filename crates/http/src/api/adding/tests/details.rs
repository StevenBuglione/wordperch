use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{READER, Series};

use super::keeping::field;
use super::*;
use crate::api::browse::tests::linked;

impl Home {
    pub(super) async fn of_two_readers() -> (Self, FakeKavita) {
        let (home, kavita) = Self::connected().await;
        linked::bind(&home.house, &home.id("bea"), &READER);
        home.permit("bea", true, false, None);
        home.syncs().await;
        (home, kavita)
    }

    pub(super) async fn syncs(&self) {
        linked::sync(&self.house, &[&self.ada, &self.bea]).await;
    }

    pub(super) async fn book_named(&self, who: &str, title: &str) -> String {
        let books = self.get(who, "books").await;
        let found = books["books"].as_array().unwrap().iter().find(|b| b["title"] == title);
        text(found.unwrap_or_else(|| panic!("{title} in {books}")), "id").to_owned()
    }

    async fn about(&self, who: &str, book: &str) -> Value {
        self.get(who, &format!("books/{book}/details")).await
    }

    pub(super) async fn changes(&self, who: &str, book: &str, field: &str, value: Value) -> Reply {
        let path = format!("books/{book}/details/{field}");
        self.ask(who, "PUT", &path, json!({ "value": value })).await
    }

    async fn restores(&self, who: &str, book: &str, field: &str) -> Reply {
        let path = format!("books/{book}/details/{field}");
        self.ask(who, "DELETE", &path, Value::Null).await
    }

    pub(super) async fn writers(&self, who: &str) -> Vec<(String, String)> {
        let authors = self.get(who, "authors").await;
        let mut names = authors["authors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|author| (text(author, "name").to_owned(), text(author, "id").to_owned()))
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    async fn finds(&self, who: &str, words: &str) -> Vec<String> {
        let found = self.get(who, &format!("search?query={words}")).await;
        let more = found["books"].as_array().map_or(&[][..], Vec::as_slice);
        let mut titles = std::iter::once(&found["top"])
            .chain(more)
            .filter(|book| !book.is_null())
            .map(|book| text(book, "title").to_owned())
            .collect::<Vec<_>>();
        titles.dedup();
        titles.sort();
        titles
    }
}

pub(super) fn names(authors: &[(String, String)]) -> Vec<&str> {
    authors.iter().map(|(name, _)| name.as_str()).collect()
}

fn brass(library: &mut [Series]) {
    let lantern = library.iter_mut().find(|series| series.name == "The Lantern").unwrap();
    lantern.revision = "r2";
    lantern.books.iter_mut().find(|book| book.id == 102).unwrap().title = "The Brass Key";
}

fn renamed(library: &mut [Series]) {
    let tales = library
        .iter_mut()
        .find(|series| series.name == "Riverside Tales")
        .unwrap();
    (tales.name, tales.revision) = ("Harbour Tales", "r2");
    tales.books[0].title = "Harbour Tales";
}

#[tokio::test]
async fn a_library_books_details_say_what_the_library_said() {
    let (home, _kavita) = Home::of_two_readers().await;
    let book = home.book_named(&home.bea, "The Iron Key").await;
    let theirs = home.about(&home.bea, &book).await;
    assert_eq!(theirs["library"], json!({ "name": "North" }));
    let north = json!({ "kind": "connection" });
    for (name, value) in [
        ("title", json!("The Iron Key")),
        ("authors", json!(["Mara Quill"])),
        ("language", json!("en")),
        ("series", json!("The Lantern")),
        ("number", json!(2.0)),
        ("description", Value::Null),
    ] {
        let expected = json!({ "field": name, "value": value, "source": north, "editable": false });
        assert_eq!(field(&theirs, name), &expected);
    }
    assert_eq!(field(&theirs, "publisher"), &Value::Null);
    let mine = home.about(&home.ada, &book).await;
    for (name, editable) in [
        ("title", true),
        ("description", true),
        ("date", true),
        ("series", false),
        ("number", false),
    ] {
        assert_eq!(field(&mine, name)["editable"], json!(editable), "{name}");
    }
    let refused = home.changes(&home.bea, &book, "title", json!("Mine")).await;
    assert_eq!(
        (refused.status, &refused.body["code"]),
        (403, &json!("permission_denied"))
    );
    assert_eq!(home.restores(&home.bea, &book, "title").await.status, 403);
    home.add(&home.carl, "road.epub", &lantern()).await;
    let path = format!("books/{book}/details");
    assert_eq!(home.ask(&home.carl, "GET", &path, Value::Null).await.status, 404);
    assert_eq!(
        home.changes(&home.carl, &book, "title", json!("Mine")).await.status,
        404
    );
}

#[tokio::test]
async fn a_change_shows_at_once_survives_the_next_sync_and_goes_back_to_what_the_library_says_now() {
    let (home, kavita) = Home::of_two_readers().await;
    let book = home.book_named(&home.bea, "The Iron Key").await;
    let before = home.writers(&home.bea).await;
    let changed = home.changes(&home.ada, &book, "title", json!("The Copper Key")).await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    assert_eq!(
        field(&changed.body, "title")["source"],
        json!({ "kind": "person", "you": true })
    );
    let credited = home
        .changes(&home.ada, &book, "authors", json!(["Tom Reed", "Jory Fenn"]))
        .await;
    assert_eq!(credited.status, 200, "{}", credited.body);

    for round in 0..3 {
        let titles = home.titles(&home.bea).await;
        assert_eq!(titles, ["Riverside Tales", "The Copper Key", "The Lantern"], "{round}");
        let authors = home.writers(&home.bea).await;
        assert_eq!(names(&authors), ["Jory Fenn", "Mara Quill", "Tom Reed"], "{round}");
        assert_eq!((&authors[0], &authors[1]), (&before[0], &before[1]), "{round}");
        let tom = home
            .get(&home.bea, &format!("authors/{}", authors[2].1.replace('/', "%2F")))
            .await;
        assert_eq!(
            (&tom["name"], &tom["books"][0]["id"]),
            (&json!("Tom Reed"), &json!(book))
        );
        assert_eq!(home.finds(&home.bea, "copper").await, ["The Copper Key"]);
        assert_eq!(home.finds(&home.bea, "reed").await, ["The Copper Key"]);
        assert_eq!(home.finds(&home.bea, "iron").await, Vec::<String>::new());
        assert_eq!(home.finds(&home.bea, "quill").await, ["The Lantern"]);
        let detail = home.get(&home.bea, &format!("books/{book}/detail")).await;
        assert_eq!(detail["book"]["title"], "The Copper Key", "{detail}");
        let theirs = home.about(&home.bea, &book).await;
        assert_eq!(field(&theirs, "title")["source"], json!({ "kind": "person" }));
        if round == 1 {
            kavita.rearrange(|library| brass(library));
        }
        home.syncs().await;
    }

    let back = home.restores(&home.ada, &book, "title").await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert_eq!(field(&back.body, "title")["value"], "The Brass Key");
    assert_eq!(field(&back.body, "title")["source"], json!({ "kind": "connection" }));
    assert_eq!(home.finds(&home.bea, "brass").await, ["The Brass Key"]);
    assert_eq!(home.restores(&home.ada, &book, "authors").await.status, 200);
    assert_eq!(home.writers(&home.bea).await, before);
    assert_eq!(home.house.count("SELECT count(*) FROM own_detail"), 0);
    assert_eq!(home.house.count("SELECT count(*) FROM found_detail"), 0);
    home.syncs().await;
    assert_eq!(
        home.titles(&home.bea).await,
        ["Riverside Tales", "The Brass Key", "The Lantern"]
    );
}

#[tokio::test]
async fn a_book_that_is_its_own_series_is_renamed_everywhere() {
    let (home, kavita) = Home::of_two_readers().await;
    let book = home.book_named(&home.bea, "Riverside Tales").await;
    assert_eq!(
        home.changes(&home.ada, &book, "title", json!("Ferry Tales"))
            .await
            .status,
        200
    );
    for round in 0..3 {
        assert_eq!(
            home.titles(&home.bea).await,
            ["Ferry Tales", "The Iron Key", "The Lantern"],
            "{round}"
        );
        let front = home.get(&home.bea, "home").await.to_string();
        assert!(
            !front.contains("Riverside Tales") && !front.contains("Harbour Tales"),
            "{round}: {front}"
        );
        assert!(front.contains("Ferry Tales"), "{round}: {front}");
        assert_eq!(
            home.finds(&home.bea, "riverside").await,
            Vec::<String>::new(),
            "{round}"
        );
        if round == 1 {
            kavita.rearrange(|library| renamed(library));
        }
        home.syncs().await;
    }
    let back = home.restores(&home.ada, &book, "title").await;
    assert_eq!(field(&back.body, "title")["value"], "Harbour Tales");
    assert_eq!(
        home.titles(&home.bea).await,
        ["Harbour Tales", "The Iron Key", "The Lantern"]
    );
    assert_eq!(home.finds(&home.bea, "harbour").await, ["Harbour Tales"]);
}

#[tokio::test]
async fn every_field_can_be_changed_and_only_to_what_can_be_shown() {
    let (home, _kavita) = Home::of_two_readers().await;
    let book = home.book_named(&home.ada, "The Iron Key").await;
    for (name, sent, kept) in [
        ("description", json!("A key and a river."), json!("A key and a river.")),
        ("date", json!("1999-04-02"), json!("1999")),
        ("language", json!("cs"), json!("cs")),
        ("authors", Value::Null, Value::Null),
    ] {
        let reply = home.changes(&home.ada, &book, name, sent).await;
        assert_eq!(reply.status, 200, "{name}: {}", reply.body);
        assert_eq!(field(&reply.body, name)["value"], kept);
    }
    let detail = home.get(&home.bea, &format!("books/{book}/detail")).await.to_string();
    for shown in ["A key and a river.", "1999"] {
        assert!(detail.contains(shown), "{shown} in {detail}");
    }
    for (name, value) in [
        ("title", Value::Null),
        ("title", json!("  ")),
        ("date", json!("last spring")),
        ("series", json!("Keys")),
        ("number", json!(7)),
        ("publisher", json!("A press")),
        ("cover", json!("x")),
    ] {
        let reply = home.changes(&home.ada, &book, name, value.clone()).await;
        assert_eq!(
            (reply.status, &reply.body["code"]),
            (422, &json!("invalid_metadata")),
            "{name}: {value}"
        );
    }
    assert_eq!(home.restores(&home.ada, &book, "series").await.status, 422);
}

#[tokio::test]
async fn an_added_book_answers_the_same_at_both_addresses() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "road.epub", &lantern()).await;
    let book = text(&item["book"], "id");
    let path = format!("{PATH}/{}/details", text(&item, "id"));
    assert_eq!(home.about(&home.bea, book).await, home.get(&home.bea, &path).await);
    let changed = home.changes(&home.bea, book, "series", json!("The Lamp Books")).await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    assert_eq!(changed.body.get("library"), None);
    assert_eq!(changed.body, home.get(&home.bea, &path).await);
    for who in [&home.ada, &home.carl] {
        home.add(who, "gate.epub", &volume("A Gate", "Tom Reed", None, ""))
            .await;
        let path = format!("books/{book}/details");
        assert_eq!(home.ask(who, "GET", &path, Value::Null).await.status, 404);
        assert_eq!(home.changes(who, book, "title", json!("Mine")).await.status, 404);
    }
    assert_eq!(
        home.restores(&home.bea, book, "series").await.body,
        home.get(&home.bea, &path).await
    );
}

#[tokio::test]
async fn ones_own_file_of_a_shared_book_has_its_own_details() {
    let home = Home::new().await;
    let shared = home.add(&home.bea, "gate.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    home.permit("carl", true, false, None);
    let again = volume(
        "The Lantern Road",
        "Mara Ellison",
        Some(("The River Gate", "3")),
        "<dc:subject>Mine</dc:subject>",
    );
    let own = home.add(&home.carl, "mine.epub", &again).await;
    let book = text(&shared["book"], "id");
    assert_eq!(own["book"]["id"], shared["book"]["id"], "{own}");
    let mine = home.changes(&home.carl, book, "title", json!("Carl's Own Road")).await;
    assert_eq!(mine.status, 200, "{}", mine.body);
    for who in [&home.ada, &home.bea] {
        let theirs = home.about(who, book).await;
        assert_eq!(field(&theirs, "title")["value"], "The Lantern Road");
        assert!(!home.get(who, "books").await.to_string().contains("Carl's Own Road"));
    }
    assert_eq!(
        home.changes(&home.ada, book, "title", json!("The Lamp Road"))
            .await
            .status,
        200
    );
    let kept = home.about(&home.carl, book).await;
    assert_eq!(field(&kept, "title")["value"], "Carl's Own Road");
}

#[tokio::test]
async fn a_change_stays_when_the_person_who_made_it_leaves() {
    let (home, _kavita) = Home::of_two_readers().await;
    home.permit("bea", true, true, None);
    let book = home.book_named(&home.bea, "The Iron Key").await;
    assert_eq!(
        home.changes(&home.bea, &book, "title", json!("The Copper Key"))
            .await
            .status,
        200
    );
    let gone = home.ask(&home.bea, "DELETE", "me", json!({})).await;
    assert!(matches!(gone.status, 200 | 204), "{} {}", gone.status, gone.body);
    let kept = home.about(&home.ada, &book).await;
    assert_eq!(field(&kept, "title")["value"], "The Copper Key");
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM own_detail WHERE edited_by IS NOT NULL"),
        0
    );
}

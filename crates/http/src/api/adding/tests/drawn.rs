use super::covers::{Drawing, drawn, draws, illustrated};
use super::*;
use crate::api::browse::tests::linked;
use wordperch_testkit::library::data::READER;

const ALWAYS: [&str; 3] = ["books", "search?query=Lantern", "books?query=Lantern"];
const WHEN_LISTED: [&str; 3] = ["home", "series", "authors"];

fn states(value: &Value, book: &str, found: &mut Vec<Value>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| states(item, book, found)),
        Value::Object(fields) => {
            if fields.get("id") == Some(&json!(book))
                && (fields.contains_key("title") || fields.contains_key("coverState"))
            {
                found.push(fields.get("coverState").cloned().unwrap_or_default());
            }
            fields.values().for_each(|field| states(field, book, found));
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

impl Home {
    async fn draw(&self, who: &str, book: &str) -> Reply {
        self.ask(who, "PUT", &format!("books/{book}/drawn-cover"), Value::Null)
            .await
    }

    async fn shows(&self, who: &str, book: &str, state: Value) {
        let detail = format!("books/{book}/detail");
        for path in ALWAYS.into_iter().chain(WHEN_LISTED).chain([detail.as_str()]) {
            let mut found = Vec::new();
            let body = self.get(who, path).await;
            states(&body, book, &mut found);
            assert!(found.iter().all(|said| *said == state), "{path}: {found:?} {body}");
            let listed = !found.is_empty() || WHEN_LISTED.contains(&path);
            assert!(listed, "{path} has no {book}: {body}");
        }
    }

    fn choices_kept(&self) -> (i64, i64) {
        (
            self.house.count("SELECT count(*) FROM own_cover"),
            self.house
                .count("SELECT count(*) FROM own_cover WHERE picture IS NOT NULL"),
        )
    }
}

#[tokio::test]
async fn the_drawn_cover_takes_the_place_of_a_picture_everywhere_and_can_be_taken_back() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let shared = home
        .add(&home.bea, "gate.epub", &volume("A Gate", "Tom Reed", None, ""))
        .await;
    home.show(&home.bea, &shared, "everyone").await;
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    let path = format!("{PATH}/{}", text(&item, "id"));
    let before = home.cover(&home.bea, book).await;
    home.shows(&home.bea, book, Value::Null).await;
    home.chooses(&home.bea, book, "a red lamp").await;
    assert_eq!(home.choices_kept(), (1, 1));

    let chosen = home.draw(&home.bea, book).await;
    let told = json!({ "drawn": true, "you": true, "editable": true, "found": { "kind": "file" } });
    assert_eq!((chosen.status, &chosen.body), (200, &told));
    assert_eq!(home.own_cover(&home.bea, book).await, told);
    assert_eq!(home.choices_kept(), (1, 0), "the picture is gone");
    assert_eq!(home.cover(&home.bea, book).await.0, 404);
    assert_eq!(home.cover_found(&home.bea, book).await, before);
    assert_eq!(home.get(&home.bea, &path).await["book"]["cover"], json!(false));
    home.shows(&home.bea, book, json!("none")).await;
    for who in [&home.ada, &home.carl] {
        assert_eq!(home.draw(who, book).await.status, 404);
    }

    let back = home.takes_back(&home.bea, book).await;
    assert_eq!(back.body, json!({ "editable": true, "found": { "kind": "file" } }));
    assert_eq!(home.choices_kept(), (0, 0));
    assert_eq!(home.cover(&home.bea, book).await, before);
    assert_eq!(home.get(&home.bea, &path).await["book"]["cover"], json!(true));
    home.shows(&home.bea, book, Value::Null).await;

    home.draw(&home.bea, book).await;
    home.chooses(&home.bea, book, "a blue lamp").await;
    assert_eq!(home.cover(&home.bea, book).await, drawn("a blue lamp"));
    home.shows(&home.bea, book, Value::Null).await;
}

#[tokio::test]
async fn a_shared_books_drawn_cover_is_everyones_and_stays_off_the_sign_in_page() {
    let Drawing { home, _folder } = draws(Home::new().await);
    home.house
        .db
        .execute(
            "INSERT OR REPLACE INTO server_setting(name,value) VALUES('sign_in_covers','true')",
            [],
        )
        .unwrap();
    let item = home.add(&home.bea, "road.epub", &illustrated()).await;
    let book = text(&item["book"], "id");
    home.show(&home.bea, &item, "everyone").await;
    home.permit("carl", true, false, None);
    home.cover(&home.carl, book).await;
    assert_eq!(home.wall(), 1);
    assert_eq!(home.draw(&home.carl, book).await.status, 403);
    assert_eq!(home.draw(&home.ada, book).await.status, 200);
    assert_eq!(home.wall(), 0);
    for who in [&home.ada, &home.bea, &home.carl] {
        assert_eq!(home.cover(who, book).await.0, 404);
        home.shows(who, book, json!("none")).await;
    }
    assert_eq!(home.wall(), 0);
    let told = home.own_cover(&home.bea, book).await;
    assert_eq!((told.get("drawn"), told.get("you")), (Some(&json!(true)), None));
}

#[tokio::test]
async fn on_ones_own_file_the_drawn_cover_is_ones_own() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let shared = home.add(&home.bea, "gate.epub", &lantern()).await;
    home.show(&home.bea, &shared, "everyone").await;
    home.permit("carl", true, false, None);
    let annotated = volume(
        "The Lantern Road",
        "Mara Ellison",
        Some(("The River Gate", "3")),
        "<dc:subject>Mine</dc:subject>",
    );
    let own = home.add(&home.carl, "mine.epub", &annotated).await;
    let book = text(&shared["book"], "id");
    assert_eq!(own["book"]["id"], shared["book"]["id"], "{own}");
    home.chooses(&home.ada, book, "for everyone").await;

    assert_eq!(home.draw(&home.carl, book).await.body["drawn"], json!(true));
    assert_eq!(home.cover(&home.carl, book).await.0, 404);
    home.shows(&home.carl, book, json!("none")).await;
    let mut by_author = Vec::new();
    let authors = home.get(&home.carl, "authors").await;
    let author = format!("authors/{}", text(&authors["authors"][0], "id").replace('/', "%2F"));
    let page = home.get(&home.carl, &author).await;
    states(&page, book, &mut by_author);
    assert_eq!(by_author, [json!("none")], "{page}");
    for who in [&home.ada, &home.bea] {
        assert_eq!(home.cover(who, book).await, drawn("for everyone"));
        home.shows(who, book, Value::Null).await;
    }

    home.takes_back(&home.carl, book).await;
    assert_eq!(home.cover(&home.carl, book).await, drawn("for everyone"));
    home.draw(&home.ada, book).await;
    home.chooses(&home.carl, book, "for carl").await;
    assert_eq!(home.cover(&home.carl, book).await, drawn("for carl"));
    home.shows(&home.carl, book, Value::Null).await;
    assert_eq!(home.cover(&home.bea, book).await.0, 404);
}

#[tokio::test]
async fn a_book_without_a_cover_only_loses_the_chosen_picture() {
    let Drawing { home, _folder } = draws(Home::new().await);
    let item = home.add(&home.bea, "gate.epub", &lantern()).await;
    let book = text(&item["book"], "id");
    let none = json!({ "editable": true, "found": { "kind": "none" } });
    let reply = home.draw(&home.bea, book).await;
    assert_eq!((reply.status, &reply.body), (200, &none));
    home.chooses(&home.bea, book, "a gate").await;
    let reply = home.draw(&home.bea, book).await;
    assert_eq!((reply.status, &reply.body), (200, &none));
    assert_eq!(home.choices_kept(), (0, 0));
}

#[tokio::test]
async fn a_library_books_cover_can_be_drawn_for_everyone_by_those_who_may() {
    let (home, _kavita) = Home::connected().await;
    let Drawing { home, _folder } = draws(home);
    linked::bind(&home.house, &home.id("bea"), &READER);
    linked::sync(&home.house, &[&home.ada, &home.bea]).await;
    let books = home.get(&home.bea, "books?series=%40north%2F10&sort=title").await;
    let book = text(&books["books"][0], "id").to_owned();
    home.permit("bea", true, false, None);
    let before = home.cover(&home.bea, &book).await;
    assert_eq!(home.draw(&home.bea, &book).await.status, 403);
    let told = home.draw(&home.ada, &book).await.body;
    assert_eq!(told["found"], json!({ "kind": "library", "name": "North" }));
    linked::sync(&home.house, &[&home.ada, &home.bea]).await;
    assert_eq!(home.cover(&home.bea, &book).await.0, 404);
    assert_eq!(home.cover_found(&home.bea, &book).await, before);
    let detail = home.get(&home.bea, &format!("books/{book}/detail")).await;
    assert_eq!(detail["book"]["coverState"], json!("none"));
    home.takes_back(&home.ada, &book).await;
    assert_eq!(home.cover(&home.bea, &book).await, before);
}

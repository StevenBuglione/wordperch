use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{Person, Series};

use super::fitting::with_two_shared;
use super::*;

const TIDY: &str = "admin/tidy";

const fn person(id: i32, name: &'static str) -> Person {
    Person {
        id,
        name,
        biography: None,
        portrait: false,
    }
}

fn also(library: &mut Vec<Series>, id: i32, name: &'static str, author: Person, books: &[(&'static str, Option<f64>)]) {
    let mut series = library.first().unwrap().clone();
    let book = series.books.first().unwrap().clone();
    (series.id, series.name, series.author) = (id, name, author);
    series.books = (1..)
        .zip(books)
        .map(|(at, (title, number))| {
            let mut book = book.clone();
            (book.id, book.title, book.number, book.isbn) = (id * 10 + at, title, *number, None);
            book.content = [book.content, format!("{id}/{at}").into_bytes()].concat();
            book
        })
        .collect();
    library.push(series);
}

fn there_twice(library: &mut Vec<Series>) {
    let lantern = library.iter_mut().find(|series| series.name == "The Lantern").unwrap();
    lantern.revision = "r2";
    lantern.books.last_mut().unwrap().number = Some(3.0);
    let mara = lantern.author;
    also(
        library,
        20,
        "Marsh Notes",
        person(20, "QUILL, MARA"),
        &[("Marsh Notes", None)],
    );
    also(
        library,
        21,
        "Reed Songs",
        person(21, "M. Quill"),
        &[("Reed Songs", None)],
    );
    also(
        library,
        22,
        "The Lantern (Quill)",
        mara,
        &[("The Second Lamp", Some(2.0)), ("The Last Lamp", Some(4.0))],
    );
}

fn about<'a>(tidy: &'a Value, about: &str) -> Vec<&'a Value> {
    let suggestions = tidy["suggestions"].as_array().unwrap().iter();
    suggestions.filter(|one| one["about"] == about).collect()
}

fn in_a_path(id: &str) -> String {
    id.replace('/', "%2F")
}

fn names(suggestion: &Value) -> Vec<&str> {
    let mut names: Vec<&str> = suggestion["sides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|side| text(side, "name"))
        .collect();
    names.sort_unstable();
    names
}

fn titles_of(suggestion: &Value, name: &str) -> Value {
    let sides = suggestion["sides"].as_array().unwrap();
    sides.iter().find(|side| side["name"] == name).unwrap()["titles"].clone()
}

impl Home {
    async fn with_some_twice() -> (Self, FakeKavita) {
        let (home, kavita) = Self::of_two_readers().await;
        kavita.rearrange(there_twice);
        home.syncs().await;
        (home, kavita)
    }

    async fn tidy(&self) -> Value {
        self.get(&self.house.owner, TIDY).await
    }

    async fn joins(&self, suggestions: Value) -> Reply {
        let body = json!({ "suggestions": suggestions });
        self.ask(&self.house.owner, "POST", &format!("{TIDY}/join"), body).await
    }

    async fn undoes(&self, step: &Value) -> Reply {
        let path = format!("{TIDY}/steps/{}", text(step, "id"));
        self.ask(&self.house.owner, "DELETE", &path, Value::Null).await
    }

    async fn never_shows(&self, who: &str, name: &str) {
        for path in ["home", "books", "series", "search?query=Quill", "search?query=Marsh"] {
            let page = self.get(who, path).await.to_string();
            assert!(!page.contains(name), "{path}: {page}");
        }
    }

    async fn everything(&self) -> Vec<Value> {
        let mut all = Vec::new();
        for who in [&self.ada, &self.bea] {
            all.push(self.get(who, "home").await["shelves"].take());
            for path in ["authors", "series", "books"] {
                all.push(self.get(who, path).await);
            }
        }
        all
    }
}

#[tokio::test]
async fn authors_and_series_that_are_there_twice_are_suggested_with_the_reason() {
    let (home, _kavita) = Home::with_some_twice().await;
    let tidy = home.tidy().await;
    let authors = about(&tidy, "author");
    assert_eq!(authors.len(), 2, "{tidy}");
    assert_eq!(authors[0]["certainty"], "spelling");
    assert_eq!(names(authors[0]), ["Mara Quill", "QUILL, MARA"]);
    assert_eq!(authors[0]["why"], json!([{ "kind": "spelling" }]));
    assert_eq!(names(authors[1]), ["M. Quill", "Mara Quill"]);
    assert_ne!(authors[1]["certainty"], "spelling");
    assert_eq!(authors[1]["why"], json!([{ "kind": "shortened" }]));
    for one in &authors {
        let stays = one["sides"]
            .as_array()
            .unwrap()
            .iter()
            .find(|side| side["id"] == one["stays"]);
        assert_eq!(stays.unwrap()["name"], "Mara Quill");
    }

    let series = about(&tidy, "series");
    assert_eq!(series.len(), 1, "{tidy}");
    assert_eq!(names(series[0]), ["The Lantern", "The Lantern (Quill)"]);
    assert_eq!(series[0]["certainty"], "likely");
    assert_eq!(
        series[0]["why"],
        json!([{ "kind": "name" }, { "kind": "author" }, { "kind": "fills", "number": 2 }])
    );
    assert_eq!(series[0]["sides"][0]["books"], 2);
    assert_eq!(series[0]["sides"][0]["covers"].as_array().unwrap().len(), 2);
    assert_eq!(
        titles_of(series[0], "The Lantern (Quill)"),
        json!(["The Second Lamp", "The Last Lamp"])
    );
    assert_eq!(titles_of(authors[0], "QUILL, MARA"), json!(["Marsh Notes"]));
    for side in authors
        .iter()
        .chain(&series)
        .flat_map(|one| one["sides"].as_array().unwrap())
    {
        for (id, title) in side["covers"]
            .as_array()
            .unwrap()
            .iter()
            .zip(side["titles"].as_array().unwrap())
        {
            assert_eq!(
                home.book_named(&home.ada, title.as_str().unwrap()).await,
                id.as_str().unwrap()
            );
        }
    }
    assert_eq!(tidy["done"], json!([]));
}

#[tokio::test]
async fn joining_shows_one_to_everybody_outlives_a_sync_and_is_undone_completely() {
    let (home, _kavita) = Home::with_some_twice().await;
    let before = home.everything().await;
    let tidy = home.tidy().await;
    let spelled = about(&tidy, "author")[0].clone();
    let lantern = about(&tidy, "series")[0].clone();
    let turned = spelled["sides"]
        .as_array()
        .unwrap()
        .iter()
        .find(|side| side["name"] == "QUILL, MARA");
    let old = text(turned.unwrap(), "id").to_owned();

    let joined = home
        .joins(json!([{ "id": spelled["id"] }, { "id": lantern["id"] }]))
        .await;
    assert_eq!(joined.status, 200, "{}", joined.body);
    assert_eq!(joined.body["done"].as_array().unwrap().len(), 2);
    for _ in 0..2 {
        for who in [&home.ada, &home.bea] {
            assert_eq!(
                details::names(&home.writers(who).await),
                ["Jory Fenn", "M. Quill", "Mara Quill"]
            );
            let page = home
                .get(who, &format!("authors/{}", in_a_path(text(&spelled, "stays"))))
                .await;
            assert!(page.to_string().contains("Marsh Notes"), "{page}");
            let old = home
                .ask(who, "GET", &format!("authors/{}", in_a_path(&old)), Value::Null)
                .await;
            assert_eq!(old.status, 404, "{}", old.body);
            let series = home
                .get(who, &format!("series/{}", in_a_path(text(&lantern, "stays"))))
                .await;
            let series = series.to_string();
            let titles = ["The Lantern", "The Second Lamp", "The Iron Key", "The Last Lamp"];
            assert!(titles.iter().all(|title| series.contains(title)), "{series}");
            let marsh = home.book_named(who, "Marsh Notes").await;
            let marsh = home.get(who, &format!("books/{marsh}/detail")).await;
            assert_eq!(marsh["book"]["author"], "Mara Quill", "{marsh}");
            home.never_shows(who, "QUILL, MARA").await;
        }
        home.syncs().await;
    }
    let after = home.tidy().await;
    assert_eq!(about(&after, "series"), Vec::<&Value>::new());
    assert_eq!(about(&after, "author").len(), 1);

    for step in after["done"].as_array().unwrap() {
        assert_eq!(home.undoes(step).await.status, 200);
        assert_eq!(home.undoes(step).await.status, 404);
    }
    assert_eq!(home.everything().await, before);
    assert_eq!(home.tidy().await, tidy);
    assert_eq!(home.house.count("SELECT count(*) FROM tidy_joined"), 0);
}

#[tokio::test]
async fn a_join_onto_one_that_is_joined_later_follows_it_and_comes_back() {
    let (home, _kavita) = Home::with_some_twice().await;
    let first = about(&home.tidy().await, "author")[0]["id"].clone();
    let joined = home.joins(json!([{ "id": first }])).await.body;
    let before = home.everything().await;
    let second = about(&joined, "author")[0].clone();
    let short = second["sides"]
        .as_array()
        .unwrap()
        .iter()
        .find(|side| side["name"] == "M. Quill")
        .unwrap();
    let joined = home.joins(json!([{ "id": second["id"], "stays": short["id"] }])).await;
    assert_eq!(joined.status, 200, "{}", joined.body);
    assert_eq!(
        details::names(&home.writers(&home.bea).await),
        ["Jory Fenn", "M. Quill"]
    );
    assert_eq!(about(&joined.body, "author"), Vec::<&Value>::new());
    let done = joined.body["done"].as_array().unwrap();
    let last = done.iter().find(|step| step["name"] == "M. Quill").unwrap();
    assert_eq!(home.undoes(last).await.status, 200);
    assert_eq!(home.everything().await, before);
}

#[tokio::test]
async fn what_is_kept_apart_is_never_suggested_again_unless_that_is_undone() {
    let (home, _kavita) = Home::with_some_twice().await;
    let tidy = home.tidy().await;
    let before = home.everything().await;
    for one in tidy["suggestions"].as_array().unwrap() {
        let path = format!("{TIDY}/suggestions/{}/apart", text(one, "id"));
        let kept = home.ask(&home.house.owner, "POST", &path, Value::Null).await;
        assert_eq!(kept.status, 200, "{}", kept.body);
        assert_eq!(
            home.ask(&home.house.owner, "POST", &path, Value::Null).await.status,
            409
        );
    }
    home.syncs().await;
    let after = home.tidy().await;
    assert_eq!(after["suggestions"], json!([]));
    assert_eq!(home.everything().await, before);
    let done = after["done"].as_array().unwrap();
    assert!(done.iter().all(|step| step["outcome"] == "apart"), "{after}");
    for step in done {
        home.undoes(step).await;
    }
    assert_eq!(home.tidy().await["suggestions"], tidy["suggestions"]);
}

#[tokio::test]
async fn a_private_book_is_never_part_of_a_suggestion_and_only_admins_see_them() {
    let home = with_two_shared().await;
    home.add(
        &home.bea,
        "a.epub",
        &volume("The Hidden Door", "ELLISON, MARA", None, ""),
    )
    .await;
    home.add(
        &home.bea,
        "b.epub",
        &volume("The Hidden Lamp", "Marla Secret", None, ""),
    )
    .await;
    home.add(&home.bea, "c.epub", &volume("The Hidden Well", "M. Secret", None, ""))
        .await;
    let tidy = home.tidy().await;
    assert_eq!(tidy, json!({ "suggestions": [], "done": [] }));
    for (method, path) in [("GET", TIDY.to_owned()), ("DELETE", format!("{TIDY}/steps/one"))] {
        for who in [&home.bea, &home.ada] {
            assert_eq!(home.ask(who, method, &path, Value::Null).await.status, 403);
        }
    }
    let nothing = home.joins(json!([])).await;
    assert_eq!(nothing.status, 422, "{}", nothing.body);
    let unknown = home.joins(json!([{ "id": "gone" }])).await;
    assert_eq!(
        (unknown.status, &unknown.body["code"]),
        (409, &json!("suggestion_changed"))
    );
}

#[tokio::test]
async fn a_join_tells_nothing_to_someone_who_does_not_see_the_other_library() {
    let (home, _kavita) = Home::of_two_readers().await;
    home.add(&home.ada, "boat.epub", &volume("The Paper Boat", "M. Quill", None, ""))
        .await;
    let paths = ["authors", "books", "series", "home", "search?query=Quill"];
    let mut before = Vec::new();
    for path in paths {
        before.push(home.get(&home.carl, path).await);
    }
    assert!(before[0].to_string().contains("M. Quill"), "{}", before[0]);
    for stays in ["Mara Quill", "M. Quill"] {
        let tidy = home.tidy().await;
        let [one] = about(&tidy, "author").try_into().unwrap();
        let sides = one["sides"].as_array().unwrap();
        let side = sides.iter().find(|side| side["name"] == stays).unwrap();
        let joined = home.joins(json!([{ "id": one["id"], "stays": side["id"] }])).await;
        assert_eq!(joined.status, 200, "{}", joined.body);
        assert_eq!(details::names(&home.writers(&home.bea).await), ["Jory Fenn", stays]);
        for (path, before) in paths.into_iter().zip(&before) {
            assert_eq!(home.get(&home.carl, path).await, *before, "{path}, {stays} stays");
        }
        assert_eq!(home.undoes(&joined.body["done"][0]).await.status, 200);
    }
}

#[tokio::test]
async fn joining_and_undoing_are_told_to_everybody() {
    let (home, _kavita) = Home::with_some_twice().await;
    let lantern = about(&home.tidy().await, "series")[0].clone();
    let before = home.mark("bea");
    let joined = home.joins(json!([{ "id": lantern["id"] }])).await;
    assert_eq!(joined.status, 200, "{}", joined.body);
    let one = home.mark("bea");
    assert_ne!(one, before);
    let undone = home.undoes(&joined.body["done"][0]).await;
    assert_eq!(undone.status, 200, "{}", undone.body);
    assert_ne!(home.mark("bea"), one);
}

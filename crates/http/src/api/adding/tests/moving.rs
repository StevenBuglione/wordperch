use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{RESTRICTED, Series};

use super::keeping::field;
use super::*;
use crate::api::browse::tests::linked;

const LEFTOVERS: &str = "SELECT (SELECT count(*) FROM catalog_series WHERE upstream_id LIKE 'wordperch:%')
    + (SELECT count(*) FROM copy_series) + (SELECT count(*) FROM own_detail) + (SELECT count(*) FROM found_detail)";

impl Home {
    async fn moves(&self, book: &str, to: &str, number: f64) {
        for (name, value) in [("series", json!(to)), ("number", json!(number))] {
            let changed = self.changes(&self.ada, book, name, value).await;
            assert_eq!(changed.status, 200, "{}", changed.body);
        }
    }

    async fn listed(&self, who: &str) -> Vec<(String, i64)> {
        let list = self.get(who, "series?covers=3").await;
        let rows = list["series"].as_array().unwrap().iter();
        rows.map(|row| (text(row, "name").to_owned(), row["books"].as_i64().unwrap()))
            .collect()
    }

    async fn series_of(&self, who: &str, book: &str) -> Option<(String, Vec<String>)> {
        let detail = self.get(who, &format!("books/{book}/detail")).await;
        let series = detail.get("series").filter(|series| !series.is_null())?;
        let id = text(series, "id").replace('@', "%40").replace('/', "%2F");
        let page = self.get(who, &format!("series/{id}")).await;
        assert_eq!(page["name"], series["name"]);
        let books = page["books"].as_array().unwrap().iter();
        let titles = books.map(|book| text(book, "title").to_owned()).collect();
        Some((text(&page, "name").to_owned(), titles))
    }
}

fn renamed(library: &mut [Series]) {
    series(library, 10).name = "The Lamp";
    let tales = series(library, 11);
    tales.name = "Harbour Tales";
    tales.books[0].title = "Harbour Tales";
}

fn series(library: &mut [Series], id: i32) -> &mut Series {
    let series = library.iter_mut().find(|series| series.id == id).unwrap();
    series.revision = "r2";
    series
}

fn page(name: &str, titles: &[&str]) -> (String, Vec<String>) {
    let titles = titles.iter().map(|title| (*title).to_owned()).collect();
    (name.to_owned(), titles)
}

#[tokio::test]
async fn a_book_moves_to_another_series_for_everyone_who_has_the_library() {
    let (home, kavita) = Home::of_two_readers().await;
    let carl = home.sees(&home.carl, &[]).await;
    let key = home.book_named(&home.bea, "The Iron Key").await;
    let tales = home.book_named(&home.bea, "Riverside Tales").await;
    home.moves(&key, "riverside  tales", 2.0).await;
    let numbered = home.changes(&home.ada, &tales, "number", json!(1)).await;
    assert_eq!(numbered.status, 200, "{}", numbered.body);

    let mut name = "Riverside Tales";
    for round in 0..3 {
        for who in [&home.ada, &home.bea] {
            assert_eq!(home.listed(who).await, [(name.to_owned(), 2)], "{round}");
            let both = page(name, &[name, "The Iron Key"]);
            assert_eq!(home.series_of(who, &key).await, Some(both.clone()), "{round}");
            assert_eq!(home.series_of(who, &tales).await, Some(both.clone()), "{round}");
            let lantern = home.book_named(who, "The Lantern").await;
            assert_eq!(home.series_of(who, &lantern).await, None, "{round}");
            let found = home.finds(who, name.split(' ').next().unwrap()).await;
            assert_eq!(found, [name, "The Iron Key"], "{round}");
            assert_eq!(home.finds(who, "lantern").await, ["The Lantern"], "{round}");
            let author = home
                .writers(who)
                .await
                .into_iter()
                .find(|(name, _)| name == "Mara Quill");
            let id = author.unwrap().1.replace('@', "%40").replace('/', "%2F");
            let author = home.get(who, &format!("authors/{id}")).await.to_string();
            assert!(!author.contains("\"name\":\"The Lantern\""), "{author}");
        }
        let told = home.about(&home.bea, &key).await;
        assert_eq!(field(&told, "series")["value"], name, "{round}");
        assert_eq!(field(&told, "series")["source"], json!({ "kind": "person" }));
        assert_eq!(home.sees(&home.carl, &[]).await, carl, "{round}");
        if round == 1 {
            kavita.rearrange(|library| renamed(library));
            name = "Harbour Tales";
        }
        home.syncs().await;
    }

    home.finishes(&home.bea, &tales).await;
    let detail = home.get(&home.bea, &format!("books/{key}/detail")).await;
    let id = text(&detail["series"], "id").replace('@', "%40").replace('/', "%2F");
    assert_eq!(home.get(&home.bea, &format!("series/{id}")).await["next"], key.as_str());
    let front = home.get(&home.bea, "home").await;
    let next = front.to_string();
    assert!(next.contains(&key) && !next.contains("The Lamp\""), "{front}");

    for name in ["series", "number"] {
        let back = home.restores(&home.ada, &key, name).await;
        assert_eq!(back.status, 200, "{}", back.body);
    }
    let told = home.about(&home.ada, &key).await;
    assert_eq!(field(&told, "series")["value"], "The Lamp");
    assert_eq!(field(&told, "number")["value"], 2.0);
    assert_eq!(home.restores(&home.ada, &tales, "number").await.status, 200);
    assert_eq!(home.listed(&home.bea).await, [("The Lamp".to_owned(), 2)]);
    assert_eq!(home.finds(&home.bea, "harbour").await, ["Harbour Tales"]);
    assert_eq!(home.house.count(LEFTOVERS), 0);
}

#[tokio::test]
async fn a_book_leaves_its_series_and_a_series_can_be_made_of_changed_books_alone() {
    let (home, _kavita) = Home::of_two_readers().await;
    let key = home.book_named(&home.ada, "The Iron Key").await;
    let lantern = home.book_named(&home.ada, "The Lantern").await;
    let ledger = home.book_named(&home.ada, "Old Ledger").await;
    let left = home.changes(&home.ada, &key, "series", Value::Null).await;
    assert_eq!(field(&left.body, "series")["value"], Value::Null);
    assert_eq!(field(&left.body, "number")["value"], Value::Null);
    for who in [&home.ada, &home.bea] {
        assert_eq!(home.listed(who).await, []);
        assert_eq!(home.series_of(who, &key).await, None);
        assert_eq!(home.finds(who, "lantern").await, ["The Lantern"]);
    }

    home.moves(&lantern, "The Harbour Books", 2.0).await;
    assert_eq!(home.listed(&home.ada).await, []);
    home.moves(&key, "The harbour books", 1.0).await;
    home.moves(&ledger, "The Harbour Books", 1.5).await;
    for round in 0..2 {
        let everything = page("The Harbour Books", &["The Iron Key", "Old Ledger", "The Lantern"]);
        assert_eq!(home.series_of(&home.ada, &key).await, Some(everything), "{round}");
        let hers = page("The Harbour Books", &["The Iron Key", "The Lantern"]);
        assert_eq!(home.series_of(&home.bea, &key).await, Some(hers), "{round}");
        assert_eq!(home.listed(&home.bea).await, [("The Harbour Books".to_owned(), 2)]);
        assert_eq!(home.finds(&home.bea, "harbour").await, ["The Iron Key", "The Lantern"]);
        home.syncs().await;
    }

    for book in [&key, &lantern, &ledger] {
        for name in ["series", "number"] {
            assert_eq!(home.restores(&home.ada, book, name).await.status, 200);
        }
    }
    assert_eq!(home.house.count(LEFTOVERS), 0);
    assert_eq!(home.listed(&home.bea).await, [("The Lantern".to_owned(), 2)]);
    let told = home.about(&home.ada, &key).await;
    assert_eq!(field(&told, "number")["value"], 2.0);
    assert_eq!(field(&told, "number")["source"], json!({ "kind": "connection" }));
}

#[tokio::test]
async fn a_changed_series_stays_when_the_library_drops_it_and_joins_the_one_it_gets_later() {
    let (home, kavita) = Home::of_two_readers().await;
    let key = home.book_named(&home.ada, "The Iron Key").await;
    let ledger = home.book_named(&home.ada, "Old Ledger").await;
    home.moves(&key, "Riverside Tales", 2.0).await;
    home.moves(&ledger, "Riverside Tales", 3.0).await;
    let gone = hold(&kavita, 11);
    home.syncs().await;
    let kept = page("Riverside Tales", &["The Iron Key", "Old Ledger"]);
    assert_eq!(home.series_of(&home.ada, &key).await, Some(kept));
    assert_eq!(home.series_of(&home.bea, &key).await, None);
    let told = home.about(&home.ada, &key).await;
    assert_eq!(field(&told, "series")["value"], "Riverside Tales");

    kavita.rearrange(|library| {
        let mut back = gone;
        (back.id, back.books[0].id) = (31, 311);
        library.push(back);
    });
    home.syncs().await;
    let all = page("Riverside Tales", &["The Iron Key", "Old Ledger", "Riverside Tales"]);
    assert_eq!(home.series_of(&home.ada, &key).await, Some(all));
    assert_eq!(
        home.house
            .count("SELECT count(*) FROM catalog_series WHERE upstream_id LIKE 'wordperch:%'"),
        0
    );
}

fn hold(kavita: &FakeKavita, id: i32) -> Series {
    let mut held = None;
    kavita.rearrange(|library| {
        let at = library.iter().position(|series| series.id == id).unwrap();
        held = Some(library.remove(at));
    });
    held.unwrap()
}

#[tokio::test]
async fn someone_who_may_not_see_the_other_books_still_has_the_book_where_it_was_moved() {
    let (home, _kavita) = Home::of_two_readers().await;
    linked::bind(&home.house, &home.id("carl"), &RESTRICTED);
    linked::sync(&home.house, &[&home.carl]).await;
    let key = home.book_named(&home.carl, "The Iron Key").await;
    assert_eq!(home.listed(&home.carl).await, [("The Lantern".to_owned(), 2)]);
    home.moves(&key, "Riverside Tales", 2.0).await;
    assert_eq!(home.listed(&home.carl).await, []);
    assert_eq!(home.series_of(&home.carl, &key).await, None);
    assert_eq!(home.listed(&home.bea).await, [("Riverside Tales".to_owned(), 2)]);
}

#[tokio::test]
async fn progress_notes_and_quotes_stay_with_a_moved_book() {
    let (home, _kavita) = Home::of_two_readers().await;
    let key = home.book_named(&home.bea, "The Iron Key").await;
    home.reads(&key).await;
    let kept = async || {
        let notes = home.get(&home.bea, &format!("books/{key}/notes")).await;
        let detail = home.get(&home.bea, &format!("books/{key}/detail")).await;
        (
            notes,
            detail["book"]["progress"].clone(),
            detail["book"]["status"].clone(),
        )
    };
    let before = kept().await;
    assert!(before.0.to_string().contains("\"quote\":\"lamp\""), "{}", before.0);
    home.moves(&key, "Riverside Tales", 2.0).await;
    assert_eq!(kept().await, before);
    home.syncs().await;
    assert_eq!(kept().await, before);
    assert_eq!(home.restores(&home.ada, &key, "series").await.status, 200);
    assert_eq!(kept().await, before);
}

#[tokio::test]
async fn only_who_may_edit_details_moves_a_book() {
    let (home, _kavita) = Home::of_two_readers().await;
    let key = home.book_named(&home.bea, "The Iron Key").await;
    home.add(&home.ada, "lamp.epub", &volume("Lone Lamp", "Nell Ash", None, ""))
        .await;
    for value in [json!("Riverside Tales"), Value::Null] {
        assert_eq!(home.changes(&home.bea, &key, "series", value).await.status, 403);
    }
    assert_eq!(
        home.changes(&home.carl, &key, "series", json!("Mine")).await.status,
        404
    );
    home.permit("bea", true, true, None);
    let moved = home.changes(&home.bea, &key, "series", json!("Riverside Tales")).await;
    assert_eq!(moved.status, 200, "{}", moved.body);
    assert_eq!(
        field(&moved.body, "series")["source"],
        json!({ "kind": "person", "you": true })
    );
    assert_eq!(home.listed(&home.ada).await, [("Riverside Tales".to_owned(), 2)]);
}

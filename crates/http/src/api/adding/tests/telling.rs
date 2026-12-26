use std::collections::BTreeMap;

use wordperch_crypto::tokens::verifier;
use wordperch_testkit::library::data::Series;

use super::*;

const ABOUT: &str =
    "Mara leaves an iron key with Jory by the river, and nobody in the town will say which door it opens.";
const TV: &str = "ttttttttttttttttttttttttttttttttttttttttttt";

fn described(library: &mut [Series]) {
    let lantern = library.iter_mut().find(|series| series.name == "The Lantern").unwrap();
    (lantern.revision, lantern.summary) = ("r2", ABOUT);
    lantern.genres = &[
        "Fic028000",
        "Arrakis",
        "Fiction / Science Fiction",
        "sci-fi",
        "HORROR",
        "England, Fiction",
    ];
    let tales = library
        .iter_mut()
        .find(|series| series.name == "Riverside Tales")
        .unwrap();
    (tales.revision, tales.genres, tales.summary) = ("r2", &["Fic028000"], "");
}

impl Home {
    fn has_a_tv(&self, who: &str) {
        self.house
            .db
            .execute(
                "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
                 VALUES('6f1c0000-0000-4000-8000-000000000001',?,'Den',?,9999999999,5)",
                rusqlite::params![self.id(who), verifier(TV).as_slice()],
            )
            .unwrap();
    }

    async fn on_the_tv(&self, book: &str) -> Reply {
        let cookie = format!("wordperch-display={TV}");
        self.ask(&cookie, "GET", &format!("display/books/{book}"), Value::Null)
            .await
    }

    fn changed_since(&self, before: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let now = self.everything_kept();
        now.into_iter()
            .filter(|(name, rows)| before.get(name) != Some(rows))
            .map(|(name, _)| name)
            .collect()
    }

    fn everything_kept(&self) -> BTreeMap<String, Vec<String>> {
        let db = &self.house.db;
        let mut tables = db.prepare("SELECT name FROM sqlite_schema WHERE type='table'").unwrap();
        let names = tables.query_map([], |row| row.get::<_, String>(0)).unwrap();
        names
            .map(|name| {
                let name = name.unwrap();
                let mut all = db.prepare(&format!("SELECT * FROM \"{name}\"")).unwrap();
                let columns = all.column_count();
                let rows = all.query_map([], |row| {
                    (0..columns)
                        .map(|at| Ok(format!("{:?}", row.get_ref(at)?)))
                        .collect::<Result<Vec<_>, _>>()
                });
                let mut rows: Vec<String> = rows.unwrap().map(|row| row.unwrap().join("|")).collect();
                rows.sort();
                (name, rows)
            })
            .collect()
    }
}

#[tokio::test]
async fn a_book_says_what_it_is_about_to_readers_and_tvs() {
    let (home, kavita) = Home::of_two_readers().await;
    kavita.rearrange(|library| described(library));
    home.syncs().await;
    home.has_a_tv("bea");
    let key = home.book_named(&home.bea, "The Iron Key").await;
    let mine = home.get(&home.bea, &format!("books/{key}")).await;
    assert_eq!(mine["summary"], ABOUT, "{mine}");
    assert_eq!(mine["genres"], json!(["Science Fiction", "Horror"]));
    let tv = home.on_the_tv(&key).await;
    assert_eq!((tv.status, &tv.body), (200, &mine));

    let tales = home.book_named(&home.bea, "Riverside Tales").await;
    let bare = home.on_the_tv(&tales).await.body;
    assert_eq!((bare.get("summary"), bare.get("genres")), (None, None), "{bare}");
    let listed = home.get(&home.bea, "books").await;
    let listed = listed["books"].as_array().unwrap();
    assert!(
        listed
            .iter()
            .all(|book| book.get("summary").is_none() && book.get("genres").is_none())
    );

    let ledger = home.book_named(&home.ada, "Old Ledger").await;
    assert_eq!(home.on_the_tv(&ledger).await.status, 404);

    let own = json!("A key that opens nothing.");
    let changed = home.changes(&home.ada, &key, "description", own.clone()).await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    assert_eq!(home.on_the_tv(&key).await.body["summary"], own);
    let detail = home.get(&home.bea, &format!("books/{key}/detail")).await;
    assert_eq!(detail["about"]["summary"], own);
    assert_eq!(detail["about"]["genres"], mine["genres"]);
}

#[tokio::test]
async fn a_book_keeps_its_year_and_its_place_in_a_series() {
    let (home, _kavita) = Home::of_two_readers().await;
    home.has_a_tv("bea");
    let dated = "UPDATE catalog_book SET release_year=1987 WHERE title='The Iron Key'";
    home.house.db.execute(dated, []).unwrap();
    let key = home.book_named(&home.bea, "The Iron Key").await;
    let list = home.get(&home.bea, "books").await;
    let mut listed = list["books"].as_array().unwrap().iter();
    let listed = listed.find(|book| book["id"] == key.as_str()).unwrap();
    assert_eq!(
        (&listed["series"], &listed["number"], &listed["year"]),
        (&json!("The Lantern"), &json!(2.0), &json!(1987))
    );
    let mine = home.get(&home.bea, &format!("books/{key}")).await;
    let tv = home.on_the_tv(&key).await.body;
    for (fact, value) in listed.as_object().unwrap() {
        assert_eq!(&mine[fact], value, "{fact}");
        assert_eq!(&tv[fact], value, "{fact}");
    }
}

#[tokio::test]
async fn looking_at_a_book_prepares_and_records_nothing() {
    let (home, _kavita) = Home::of_two_readers().await;
    home.has_a_tv("bea");
    let key = home.book_named(&home.bea, "The Iron Key").await;
    let before = home.everything_kept();
    for _ in 0..3 {
        assert_eq!(home.on_the_tv(&key).await.status, 200);
        home.get(&home.bea, &format!("books/{key}")).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let only_when_the_tv_was_last_seen = ["display_device"];
    assert_eq!(home.changed_since(&before), only_when_the_tv_was_last_seen);
    home.opens(&home.bea, &key).await;
    assert!(home.changed_since(&before).contains(&"reading_edition".to_owned()));
}

#[tokio::test]
async fn a_book_asks_its_library_once_who_may_read_it() {
    let (home, kavita) = Home::of_two_readers().await;
    let key = home.book_named(&home.bea, "The Iron Key").await;
    let path = format!("books/{key}");
    home.get(&home.bea, &path).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = kavita.asked();
    let told = home.get(&home.bea, &path).await;
    assert_eq!(told["title"], "The Iron Key");
    let (who, libraries, series) = (1, 1, 1);
    assert_eq!(kavita.asked() - before, who + libraries + series);
}

use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;

use super::stocked::{PLAIN, Stocked, Volume};

const TV: &str = "ttttttttttttttttttttttttttttttttttttttttttt";

fn ids(list: &Value) -> Vec<&str> {
    let books = list["books"].as_array().unwrap().iter();
    books.map(|book| book["id"].as_str().unwrap()).collect()
}

fn letters(list: &Value) -> Vec<(&str, i64)> {
    let letters = list["letters"].as_array().unwrap().iter();
    letters
        .map(|one| (one["letter"].as_str().unwrap(), one["at"].as_i64().unwrap()))
        .collect()
}

impl Stocked {
    fn titled(&self, book: &str, title: &str, sorted: &str) {
        self.run(
            "UPDATE catalog_book SET title=?, sort_title=? WHERE book_id=?",
            [title, sorted, book],
        );
    }

    async fn on_the_tv(&self, path: &str) -> Value {
        let cookie = format!("wordperch-display={TV}");
        let reply = self.linked.house.call("GET", path, &cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    async fn books_from(&self, at: i64) -> Vec<String> {
        let mut found = Vec::new();
        let mut asked = format!("at={at}");
        loop {
            let page = self.on_the_tv(&format!("display/books?sort=title&{asked}")).await;
            assert_eq!((page.get("letters"), &page["total"]), (None, &json!(85)));
            found.extend(ids(&page).into_iter().map(str::to_owned));
            match page["nextCursor"].as_str() {
                Some(cursor) => asked = format!("cursor={cursor}"),
                None => return found,
            }
        }
    }
}

async fn odd_titles() -> Stocked {
    let titles = [
        ("eclair", "Éclair", "éclair"),
        ("eagle", "Eagle", "eagle"),
        ("ember", "The Ember", "ember"),
        ("zoo", "Zoo", "zoo"),
        ("quiet", "“Quiet”", "“quiet”"),
        ("quarry", "A Quarry", "quarry"),
        ("angstrom", "Ångström", "ångström"),
        ("apple", "apple", "apple"),
        ("gates", "7 Gates", "7 gates"),
        ("apples", "Яблоки", "яблоки"),
    ];
    let volumes: Vec<Volume<'_>> = (1..)
        .zip(&titles)
        .map(|(series, (id, ..))| Volume {
            id,
            series: (series, id),
            genres: if series % 2 == 0 { &["Fantasy"] } else { &["History"] },
            section: usize::from(*id == "quarry"),
            ..PLAIN
        })
        .collect();
    let stocked = Stocked::with(&volumes).await;
    for (id, title, sorted) in titles {
        stocked.titled(id, title, sorted);
    }
    stocked
}

#[tokio::test]
async fn order_and_letters_agree_for_accents_articles_quotes_and_digits() {
    let stocked = odd_titles().await;
    let list = stocked.get("books?sort=title&letters=true").await;
    let order = [
        "angstrom", "apple", "eagle", "eclair", "ember", "quarry", "quiet", "zoo", "gates", "apples",
    ];
    assert_eq!(ids(&list), order);
    assert_eq!(letters(&list), [("A", 0), ("E", 2), ("Q", 5), ("Z", 7), ("#", 8)]);
    for (at, book) in order.iter().enumerate() {
        let from = stocked.get(&format!("books?sort=title&at={at}")).await;
        assert_eq!(ids(&from).first(), Some(book), "{at}");
        assert_eq!(from["total"], 10);
    }
    let end = stocked.get("books?sort=title&at=10").await;
    assert_eq!((ids(&end).len(), &end["nextCursor"]), (0, &Value::Null));
}

#[tokio::test]
async fn letters_count_only_what_is_asked_for_and_may_be_seen() {
    let stocked = odd_titles().await;
    let fantasy = stocked.get("books?sort=title&letters=true&genre=fantasy").await;
    assert_eq!(ids(&fantasy), ["apple", "eagle", "quarry", "zoo", "apples"]);
    assert_eq!(letters(&fantasy), [("A", 0), ("E", 1), ("Q", 2), ("Z", 3), ("#", 4)]);
    stocked.read_elsewhere("zoo", 40, "2026-05-01T00:00:00");
    stocked.read_elsewhere("eclair", 40, "2026-04-01T00:00:00");
    let reading = stocked.get("books?sort=title&letters=true&status=reading").await;
    assert_eq!(
        (ids(&reading), letters(&reading)),
        (vec!["eclair", "zoo"], vec![("E", 0), ("Z", 1)])
    );
    let unread = stocked.get("books?sort=title&status=unread&at=2").await;
    assert_eq!(ids(&unread), ["eagle", "ember", "quarry", "quiet", "gates", "apples"]);
    let nothing = stocked.get("books?sort=title&letters=true&status=finished").await;
    assert_eq!(nothing["letters"], json!([]));

    stocked.linked.allow_only("@north/1");
    let seen = stocked.get("books?sort=title&letters=true").await;
    assert!(!ids(&seen).contains(&"quarry"));
    assert_eq!(letters(&seen), [("A", 0), ("E", 2), ("Q", 5), ("Z", 6), ("#", 7)]);
    assert_eq!(ids(&stocked.get("books?sort=title&at=5").await)[0], "quiet");
}

async fn many() -> (Stocked, Vec<String>) {
    let names: Vec<String> = (10..95).map(|n| format!("{}-{n}", ["a", "m", "x"][n % 3])).collect();
    let volumes: Vec<Volume<'_>> = (1..)
        .zip(&names)
        .map(|(series, id)| Volume {
            id,
            series: (series, id),
            ..PLAIN
        })
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    (Stocked::with(&volumes).await, sorted)
}

#[tokio::test]
async fn a_jump_goes_on_to_the_end_without_gaps_on_readers_and_tvs() {
    let (stocked, sorted) = many().await;
    stocked.run(
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
         VALUES('6f1c0000-0000-4000-8000-000000000001',?,'Den',?,9999999999,5)",
        params![stocked.ada, verifier(TV).as_slice()],
    );
    let first = stocked.on_the_tv("display/books?sort=title&letters=true").await;
    assert_eq!(
        letters(&first),
        letters(&stocked.get("books?sort=title&letters=true").await)
    );
    for (_, at) in letters(&first) {
        let found = stocked.books_from(at).await;
        assert_eq!(found, sorted[usize::try_from(at).unwrap()..], "{at}");
    }
}

#[tokio::test]
async fn a_book_that_moves_away_does_not_disturb_the_next_page() {
    let (stocked, sorted) = many().await;
    let page = stocked.get("books?sort=title&letters=true").await;
    let last = ids(&page).last().unwrap().to_string();
    stocked.titled(&last, "x last", "x last");
    let cursor = page["nextCursor"].as_str().unwrap();
    let next = stocked
        .get(&format!("books?sort=title&letters=true&cursor={cursor}"))
        .await;
    assert_eq!(ids(&next), sorted[30..60]);
    assert!(next.get("letters").is_none());
}

#[tokio::test]
async fn older_apps_see_the_same_list_as_before() {
    let stocked = odd_titles().await;
    let list = stocked.get("books?sort=title").await;
    assert_eq!(
        ids(&list),
        [
            "gates", "apple", "eagle", "ember", "quarry", "zoo", "angstrom", "eclair", "apples", "quiet"
        ]
    );
    assert!(list.get("letters").is_none());
    assert_eq!(stocked.get("books?sort=title&letters=false").await, list);
    stocked.read_elsewhere("zoo", 40, "2026-05-01T00:00:00");
    stocked.read_elsewhere("eclair", 40, "2026-04-01T00:00:00");
    assert_eq!(
        ids(&stocked.get("books?sort=title&status=reading").await),
        ["zoo", "eclair"]
    );
}

#[tokio::test]
async fn a_place_needs_the_title_order_and_no_cursor() {
    let (stocked, _) = many().await;
    let first = stocked.get("books?sort=title").await;
    let cursor = first["nextCursor"].as_str().unwrap();
    for bad in [
        "at=3".to_owned(),
        "sort=author&at=3".to_owned(),
        "sort=added&letters=true".to_owned(),
        "sort=title&at=-1".to_owned(),
        "sort=title&at=1.5".to_owned(),
        "sort=title&at=".to_owned(),
        "sort=title&letters=yes".to_owned(),
        format!("sort=title&at=3&cursor={cursor}"),
    ] {
        let refused = stocked.refused(&format!("books?{bad}")).await;
        assert_eq!(refused, (422, json!("invalid_catalog_query")), "{bad}");
    }
    let went_on = stocked.get(&format!("books?sort=title&cursor={cursor}")).await;
    assert_eq!(ids(&went_on).len(), 30);
}

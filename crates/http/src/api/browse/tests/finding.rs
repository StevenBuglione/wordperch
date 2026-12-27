use serde_json::{Value, json};

use super::stocked::{PLAIN, Stocked, Volume, one};

const FANTASY: &[&str] = &["fantasy"];

async fn library() -> Stocked {
    let volume = |id, series, genres, words| Volume {
        id,
        series: (series, id),
        genres,
        words,
        ..PLAIN
    };
    Stocked::with(&[
        volume("short", 1, FANTASY, 20_000),
        volume("long", 2, &["Fantasy", "History"], 90_000),
        volume("comic", 3, &["Fantasy", "#shelf"], 0),
        volume("diary", 4, &["History"], 30_000),
        Volume {
            section: 1,
            ..volume("closed", 5, &["History", "Poetry"], 40_000)
        },
    ])
    .await
}

fn ids(list: &Value) -> Vec<&str> {
    let books = list["books"].as_array().unwrap().iter();
    books.map(|book| book["id"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn genres_are_counted_for_books_the_reader_may_open() {
    let stocked = library().await;
    assert_eq!(
        stocked.get("genres").await,
        json!({"genres": [{"name": "Fantasy", "books": 3}, {"name": "History", "books": 3}, {"name": "Poetry", "books": 1}]})
    );
    stocked.linked.allow_only("@north/1");
    let genres = stocked.get("genres?covers=2").await["genres"].clone();
    assert_eq!(genres.as_array().unwrap().len(), 2);
    let covers = |genre: &Value| {
        let covers = genre["covers"].as_array().unwrap().iter();
        covers
            .map(|cover| cover["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (&genres[0]["name"], &genres[0]["books"]),
        (&json!("Fantasy"), &json!(3))
    );
    assert_eq!(covers(&genres[0]), ["comic", "long"]);
    assert_eq!(
        (&genres[1]["name"], &genres[1]["books"]),
        (&json!("History"), &json!(2))
    );
    assert_eq!(covers(&genres[1]), ["diary", "long"]);
    assert_eq!(stocked.refused("genres?covers=9").await.0, 422);
}

#[tokio::test]
async fn genre_state_and_length_work_together() {
    let stocked = library().await;
    let ada = stocked.ada.clone();
    stocked.finish(&ada, "short", 5);
    stocked.read_elsewhere("diary", 40, "2026-05-01T00:00:00");
    let fantasy = stocked.get("books?genre=FANTASY&sort=title").await;
    assert_eq!(ids(&fantasy), ["comic", "long", "short"]);
    assert_eq!(fantasy["total"], 3);
    assert_eq!(
        fantasy["counts"],
        json!({"all": 3, "reading": 0, "unread": 2, "finished": 1})
    );
    for (asked, found) in [
        ("genre=fantasy&status=unread&sort=length", vec!["long", "comic"]),
        ("maxMinutes=120&sort=length", vec!["short", "diary"]),
        ("maxMinutes=120&wpm=200&sort=length", vec!["short"]),
        ("minMinutes=120&sort=length", vec!["diary", "closed", "long"]),
        ("minMinutes=121&maxMinutes=200", vec!["closed"]),
        ("genre=history&maxMinutes=130&status=reading", vec!["diary"]),
        ("status=reading&sort=length&genre=Fantasy", vec![]),
        ("genre=nothing", vec![]),
        ("genre=%23shelf", vec![]),
        ("sort=length", vec!["short", "diary", "closed", "long", "comic"]),
    ] {
        let list = stocked.get(&format!("books?{asked}")).await;
        assert_eq!(ids(&list), found, "{asked}");
        assert_eq!(list["total"], found.len(), "{asked}");
    }
    for bad in [
        "genre=",
        "minMinutes=0",
        "maxMinutes=600001",
        "maxMinutes=two",
        "sort=size",
    ] {
        let refused = stocked.refused(&format!("books?{bad}")).await;
        assert_eq!(refused, (422, json!("invalid_catalog_query")), "{bad}");
    }
}

#[tokio::test]
async fn the_last_opened_books_come_first_on_every_page() {
    let many: Vec<String> = (10..75).map(|n| format!("book-{n}")).collect();
    let volumes: Vec<Volume<'_>> = (1..)
        .zip(&many)
        .map(|(series, id)| Volume {
            id,
            series: (series, id),
            ..PLAIN
        })
        .collect();
    let stocked = Stocked::with(&volumes).await;
    let opened: Vec<&String> = many.iter().step_by(2).collect();
    for (minute, book) in opened.iter().enumerate() {
        stocked.read_elsewhere(book, 5, &format!("2026-05-01T00:{minute:02}:00.1234567"));
    }
    let mut seen: Vec<String> = Vec::new();
    let mut next = String::new();
    loop {
        let list = stocked.get(&format!("books?sort=opened{next}")).await;
        seen.extend(ids(&list).into_iter().map(str::to_owned));
        let Some(cursor) = list["nextCursor"].as_str() else {
            break;
        };
        next = format!("&cursor={cursor}");
    }
    let first: Vec<&String> = seen.iter().take(opened.len()).collect();
    assert_eq!(first, opened.iter().rev().copied().collect::<Vec<_>>());
    let added = stocked.get("books?sort=added&status=unread").await;
    let after: Vec<&str> = seen.iter().skip(opened.len()).map(String::as_str).collect();
    let newest = ids(&added);
    let shared = newest.len().min(after.len());
    assert!(shared > 0);
    assert_eq!(after[..shared], newest[..shared]);
    assert_eq!(seen.len(), many.len());
    let list = stocked.get("books?sort=opened&author=@north%2F7").await;
    assert_eq!(one(&list["books"], opened[opened.len() - 1])["status"], "reading");
}

#[tokio::test]
async fn a_title_with_the_word_comes_before_a_book_that_only_belongs_to_such_a_series() {
    let volume = |id, series, name| Volume {
        id,
        series: (series, name),
        ..PLAIN
    };
    let stocked = Stocked::with(&[
        volume("aged-oak", 1, "River Tales"),
        volume("old-river", 2, "Old River"),
        volume("riverside", 3, "Riverside"),
        volume("the-river-gate", 4, "The River Gate"),
        volume("river", 5, "River"),
        volume("mill", 6, "The River Books"),
    ])
    .await;
    stocked.run(
        "UPDATE catalog_book SET sort_title='river gate' WHERE book_id='the-river-gate'",
        [],
    );
    stocked.run(
        "UPDATE catalog_series SET sort_name='river books' WHERE upstream_id=6",
        [],
    );
    let closest = ["river", "the-river-gate", "riverside", "old-river", "aged-oak", "mill"];
    for path in ["search?query=river", "books?query=River&sort=title"] {
        assert_eq!(ids(&stocked.get(path).await), closest, "{path}");
    }
    let gate = stocked.get("search?query=river%20gate").await;
    assert_eq!(ids(&gate), ["the-river-gate"]);
}

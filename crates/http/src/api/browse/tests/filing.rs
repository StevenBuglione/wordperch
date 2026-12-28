use serde_json::Value;

use super::stocked::{PLAIN, Stocked, Volume};

fn letters(list: &Value) -> Vec<(&str, &str)> {
    let entries = list.as_array().unwrap().iter();
    entries
        .map(|entry| (entry["name"].as_str().unwrap(), entry["letter"].as_str().unwrap()))
        .collect()
}

#[tokio::test]
async fn authors_are_filed_by_surname_and_several_people_as_written() {
    const WRITERS: [&str; 9] = [
        "Zoë Adler",
        "Ruth K. Le Marsh",
        "Ada Wren & Owen Beck",
        "Élodie Émile",
        "Owen Beck",
        "Adler, Bea",
        "Kay van der Linden",
        "北野 春",
        "1000 Voices Press 7",
    ];
    let writers: Vec<[(i64, &str); 1]> = (1..).zip(WRITERS).map(|writer| [writer]).collect();
    let volumes: Vec<Volume<'_>> = (1..)
        .zip(["a", "b", "c", "d", "e", "f", "g", "h", "i"])
        .zip(&writers)
        .map(|((series, id), writers)| Volume {
            id,
            series: (series, id),
            writers,
            ..PLAIN
        })
        .collect();
    let stocked = Stocked::with(&volumes).await;
    let authors = stocked.get("authors").await["authors"].clone();
    assert_eq!(
        letters(&authors),
        [
            ("Ada Wren & Owen Beck", "A"),
            ("Adler, Bea", "A"),
            ("Zoë Adler", "A"),
            ("Owen Beck", "B"),
            ("Élodie Émile", "E"),
            ("Ruth K. Le Marsh", "L"),
            ("Kay van der Linden", "V"),
            ("1000 Voices Press 7", "#"),
            ("北野 春", "#"),
        ]
    );
    let found = stocked.get("search?query=beck").await["authors"].clone();
    assert_eq!(letters(&found).len(), 2);
}

#[tokio::test]
async fn a_given_sort_name_decides_where_an_author_is_filed() {
    let writers: [&[(i64, &str)]; 2] = [&[(1, "Mara Quill")], &[(2, "Owen Beck")]];
    let volumes: Vec<Volume<'_>> = (1..)
        .zip(["a", "b"])
        .zip(writers)
        .map(|((series, id), writers)| Volume {
            id,
            series: (series, id),
            writers,
            ..PLAIN
        })
        .collect();
    let stocked = Stocked::with(&volumes).await;
    let give = |origin: &str, name: &str| {
        stocked.run(
            "INSERT INTO person_detail(connection_id,person_id,field,origin,outcome,text,checked_at)
             SELECT DISTINCT connection_id,'1','sort_name',?,'value',?,1 FROM catalog_writer",
            [origin, name],
        );
    };
    give("source:made-up", "Zell, Mara");
    give("library", "Ámber, Mara");
    let authors = stocked.get("authors").await["authors"].clone();
    assert_eq!(letters(&authors), [("Mara Quill", "A"), ("Owen Beck", "B")]);
    assert_eq!(authors[0]["sortName"], "Ámber, Mara");
    assert!(authors[1].get("sortName").is_none(), "{}", authors[1]);
    let page = stocked.get("authors/@north%2F1").await;
    assert_eq!(page["sortName"], "Ámber, Mara", "{page}");
}

#[tokio::test]
async fn books_by_author_follow_the_sort_name_the_surname_and_no_accents() {
    let writers: [&[(i64, &str)]; 7] = [
        &[(1, "Zoë Adler")],
        &[(2, "Ann Zorn")],
        &[(3, "Élodie Émile")],
        &[(4, "Owen Eck")],
        &[(5, "Bea Frost")],
        &[(6, "Mara Quill"), (1, "Zoë Adler")],
        &[(1, "Zoë Adler")],
    ];
    let titles = ["The Éclipse", "Lamps", "Rain", "Ash", "Snow", "Moss", "Echo"];
    let ids = ["a", "b", "c", "d", "e", "f", "g"];
    let volumes: Vec<Volume<'_>> = (1..)
        .zip(ids)
        .zip(writers)
        .map(|((series, id), writers)| Volume {
            id,
            series: (series, id),
            writers,
            ..PLAIN
        })
        .collect();
    let stocked = Stocked::with(&volumes).await;
    for (id, title) in ids.into_iter().zip(titles) {
        let sorted = title.trim_start_matches("The ").to_lowercase();
        stocked.run(
            "UPDATE catalog_book SET title=?, sort_title=? WHERE book_id=?",
            [title, &sorted, id],
        );
    }
    let give = |origin: &str, outcome: &str, name: Option<&str>| {
        stocked.run(
            "INSERT OR REPLACE INTO person_detail(connection_id,person_id,field,origin,outcome,text,checked_at)
             SELECT DISTINCT connection_id,'6','sort_name',?,?,?,1 FROM catalog_writer",
            [Some(origin), Some(outcome), name],
        );
    };
    let order = async || -> Vec<String> {
        let list = stocked.get("books?sort=author").await;
        let books = list["books"].as_array().unwrap().iter();
        books.map(|book| book["title"].as_str().unwrap().to_owned()).collect()
    };
    let by_surname = ["Echo", "The Éclipse", "Ash", "Rain", "Snow", "Moss", "Lamps"];
    assert_eq!(order().await, by_surname);
    give("source:made-up", "value", Some("Ámber, Mara"));
    assert_eq!(
        order().await,
        ["Echo", "The Éclipse", "Moss", "Ash", "Rain", "Snow", "Lamps"]
    );
    give("admin", "removed", None);
    assert_eq!(order().await, by_surname);
}

#[tokio::test]
async fn series_are_filed_without_their_article_and_an_authors_other_books_by_title() {
    let volume = |id, series, number, year| Volume {
        id,
        series,
        number,
        year,
        ..PLAIN
    };
    let stocked = Stocked::with(&[
        volume("zephyr-two", (1, "Zephyr"), Some(2.0), Some(1990)),
        volume("zephyr-one", (1, "Zephyr"), Some(1.0), Some(2010)),
        volume("elm-one", (2, "Elm Row"), Some(1.0), None),
        volume("elm-two", (2, "Elm Row"), Some(2.0), None),
        volume("sevens-one", (3, "7 Gates"), Some(1.0), None),
        volume("sevens-two", (3, "7 Gates"), Some(2.0), None),
        volume("the-quay", (4, "a quay"), None, Some(1901)),
        volume("moth", (5, "z moth"), None, Some(2001)),
        volume("an-orchard", (6, "an orchard"), None, None),
    ])
    .await;
    stocked.run("UPDATE catalog_book SET position=number WHERE number IS NOT NULL", []);
    stocked.run(
        "UPDATE catalog_book SET sort_title=replace(replace(sort_title,'the ',''),'an ','')",
        [],
    );
    let series = stocked.get("series").await["series"].clone();
    assert_eq!(letters(&series), [("Elm Row", "E"), ("Zephyr", "Z"), ("7 Gates", "#")]);
    let books = stocked.get("authors/@north%2F7").await["books"].clone();
    let titles: Vec<&str> = books
        .as_array()
        .unwrap()
        .iter()
        .map(|book| book["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        [
            "elm-one",
            "elm-two",
            "zephyr-one",
            "zephyr-two",
            "sevens-one",
            "sevens-two",
            "moth",
            "an-orchard",
            "the-quay",
        ]
    );
}

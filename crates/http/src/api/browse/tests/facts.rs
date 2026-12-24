use serde_json::{Value, json};

use super::stocked::{PLAIN, Stocked, Volume, one};

const HARBOUR: (i64, &str) = (10, "Harbour");

async fn harbour() -> Stocked {
    let stocked = Stocked::with(&[
        Volume {
            id: "gate",
            series: HARBOUR,
            number: Some(1.0),
            words: 91_400,
            ..PLAIN
        },
        Volume {
            id: "salt",
            series: HARBOUR,
            number: Some(2.0),
            ..PLAIN
        },
    ])
    .await;
    let ada = stocked.ada.clone();
    stocked.finish(&ada, "gate", 500);
    stocked.finish(&ada, "gate", 900);
    stocked.rate(&ada, "gate", "loved");
    stocked.finish("someone-else", "salt", 700);
    stocked.rate("someone-else", "salt", "not");
    stocked
}

#[tokio::test]
async fn every_list_says_a_books_length_and_the_readers_own_rating_and_finish() {
    let stocked = harbour().await;
    for path in [
        "books",
        "books?status=finished",
        "authors/@north%2F7",
        "series/@north%2F10",
        "search?query=gate",
        "home",
    ] {
        let list = stocked.get(path).await["books"].clone();
        let gate = one(&list, "gate");
        assert_eq!(gate["rating"], "loved", "{path}");
        assert_eq!(gate["finishedAt"], 900, "{path}");
        if path != "home" {
            assert_eq!(gate["words"], 91_400, "{path}");
        }
    }
}

#[tokio::test]
async fn unknown_facts_and_another_readers_are_left_out() {
    let stocked = harbour().await;
    for path in ["books", "series/@north%2F10", "home"] {
        let list = stocked.get(path).await["books"].clone();
        let salt = one(&list, "salt").as_object().unwrap();
        for field in ["rating", "finishedAt"] {
            assert!(!salt.contains_key(field), "{path} says {field}");
        }
        assert!(path == "home" || !salt.contains_key("words"), "{path} says words");
    }
}

#[tokio::test]
async fn a_book_started_over_keeps_its_rating_but_has_no_finish_day() {
    let stocked = harbour().await;
    stocked.run("DELETE FROM reader_book_mark WHERE principal_id=?", [&stocked.ada]);
    for path in ["books", "home"] {
        let list = stocked.get(path).await["books"].clone();
        let gate = one(&list, "gate").as_object().unwrap();
        assert_eq!(gate["rating"], "loved", "{path}");
        assert!(!gate.contains_key("finishedAt"), "{path}");
    }
}

#[tokio::test]
async fn a_book_names_all_its_authors_and_both_of_them_list_it() {
    let stocked = Stocked::with(&[
        Volume {
            id: "gate",
            series: HARBOUR,
            writers: &[(9, "Ruth Marsh"), (8, "Owen Beck")],
            ..PLAIN
        },
        Volume {
            id: "salt",
            series: HARBOUR,
            ..PLAIN
        },
    ])
    .await;
    for path in [
        "books",
        "authors/9",
        "authors/8",
        "series/10",
        "search?query=gate",
        "home",
    ] {
        let list = stocked.get(&path.replace("s/", "s/@north%2F")).await["books"].clone();
        let gate = one(&list, "gate").clone();
        let ids: Vec<&str> = gate["authors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["Ruth Marsh", "Owen Beck"], "{path}");
        for author in gate["authors"].as_array().unwrap() {
            let found = stocked.get("authors").await["authors"].clone();
            let known = found.as_array().unwrap().iter().any(|a| a["id"] == author["id"]);
            assert!(known, "{author} opens nobody");
        }
    }
}

#[tokio::test]
async fn a_year_of_writing_is_only_given_when_it_is_known() {
    let stocked = harbour().await;
    let learn = |book: &str, year: i64| {
        stocked.run(
            "INSERT OR REPLACE INTO work_first_published VALUES(?,'some-source',?,1)",
            rusqlite::params![book, year],
        );
    };
    let series = async || {
        let list = stocked.get("series").await["series"][0].clone();
        let page = stocked.get("series/@north%2F10").await;
        for field in ["publishedFrom", "publishedTo"] {
            assert_eq!(list[field], page[field], "{field}");
        }
        (page["publishedFrom"].clone(), page["publishedTo"].clone())
    };
    assert_eq!(series().await, (Value::Null, Value::Null));
    learn("gate", -380);
    assert_eq!(series().await, (Value::Null, Value::Null), "one year is missing");
    for path in ["books", "home", "series/@north%2F10"] {
        let list = stocked.get(path).await["books"].clone();
        assert_eq!(one(&list, "gate")["firstPublished"], -380, "{path}");
        assert!(one(&list, "salt").get("firstPublished").is_none(), "{path}");
    }
    learn("salt", 1911);
    assert_eq!(series().await, (json!(-380), json!(1911)));
}

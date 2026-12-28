use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use serde_json::{Value, json};
use wordperch_content::audio::AudioFormat;
use wordperch_content::audiobook::Recording;
use wordperch_content::helper::{Helper, Limits};

use super::shelving::{Shelf, text};

const SAID_IN_THE_FILE: &str = r#"#!/bin/sh
read -r asked
told=
rest=$asked
while [ "$rest" != "${rest#*/proc/}" ]; do
  rest=${rest#*/proc/}
  read -r one <"/proc/${rest%%'"'*}"
  told="$told${told:+,}$one"
done
printf '%s' '{"status":"done","result":{"kind":"audiobook","recordings":['"$told"']}}'
"#;

fn told(title: &str, number: Option<f64>) -> Vec<u8> {
    told_in(Some("The Perch"), title, number)
}

fn told_in(series: Option<&str>, title: &str, number: Option<f64>) -> Vec<u8> {
    let recording = Recording {
        format: Some(AudioFormat::M4a),
        length_ms: Some(60_000),
        title: Some(title.to_owned()),
        author: Some("A. Writer".to_owned()),
        series: series.map(str::to_owned),
        series_number: number,
        ..Recording::default()
    };
    serde_json::to_vec(&recording).unwrap()
}

async fn shelf(books: &[(&str, Option<f64>)]) -> Shelf {
    let mut shelf = Shelf::new(None).await;
    let root = shelf.house.server.library_files().root;
    fs::remove_dir_all(root.join("Shelf/Tide")).unwrap();
    let program = shelf.house.state().join("said");
    fs::write(&program, SAID_IN_THE_FILE).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Arc::get_mut(&mut shelf.house.server).unwrap().prepare.helper = Some(Helper::new(program, Limits::default()));
    for (title, number) in books {
        shelf.put(&format!("{title}.m4b"), &told(title, *number));
    }
    shelf.scan().await;
    shelf
}

fn titles(books: &Value) -> Vec<(String, Option<f64>)> {
    let title = |book: &Value| (book["title"].as_str().unwrap().to_owned(), book["number"].as_f64());
    books.as_array().unwrap().iter().map(title).collect()
}

fn in_a_path(id: &Value) -> String {
    id.as_str().unwrap().replace('/', "%2F")
}

async fn administers(shelf: &Shelf) {
    let me = shelf.get("me").await["id"].as_str().unwrap().to_owned();
    shelf
        .house
        .db
        .execute("INSERT INTO admin_account(principal_id,linked_at) VALUES(?,1)", [me])
        .unwrap();
}

async fn series(shelf: &Shelf) -> Value {
    let id = shelf.get("series").await["series"][0]["id"].clone();
    shelf.get(&format!("series/{}", in_a_path(&id))).await
}

async fn one_after_another(shelf: &Shelf) -> Vec<String> {
    let page = series(shelf).await;
    let first = &page["books"][0];
    let mut heard = vec![first["title"].as_str().unwrap().to_owned()];
    let mut id = first["id"].clone();
    loop {
        let next = shelf.get(&format!("books/{}/next-issue", in_a_path(&id))).await["book"].clone();
        let Some(title) = next["title"].as_str() else {
            return heard;
        };
        heard.push(title.to_owned());
        assert!(heard.len() < 20, "{heard:?}");
        id = next["id"].clone();
    }
}

fn plain(titles: &[&str]) -> Vec<(String, Option<f64>)> {
    titles.iter().map(|title| ((*title).to_owned(), None)).collect()
}

#[tokio::test]
async fn recordings_without_a_number_follow_by_title_and_show_none() {
    let shelf = shelf(&[("Perch 10", None), ("Perch 2", None), ("Perch 1", None)]).await;
    let expected = ["Perch 1", "Perch 2", "Perch 10"];
    assert_eq!(titles(&series(&shelf).await["books"]), plain(&expected));
    assert_eq!(one_after_another(&shelf).await, expected);
}

#[tokio::test]
async fn numbered_recordings_and_texts_come_first_and_the_others_after_them() {
    let shelf = shelf(&[
        ("A Late Tale", None),
        ("Dusk", Some(2.0)),
        ("Another 10", None),
        ("Another 9", None),
        ("Night", Some(2.5)),
    ])
    .await;
    let place = r#"<meta name="calibre:series" content="The Perch"/><meta name="calibre:series_index" content="1"/>"#;
    shelf.put("morning.epub", &text("Zenith Morning", place));
    shelf.scan().await;
    let expected = [
        ("Zenith Morning", Some(1.0)),
        ("Dusk", Some(2.0)),
        ("Night", Some(2.5)),
        ("A Late Tale", None),
        ("Another 9", None),
        ("Another 10", None),
    ];
    let expected = expected.map(|(title, number)| (title.to_owned(), number));
    assert_eq!(titles(&series(&shelf).await["books"]), expected);
    let names: Vec<_> = expected.iter().map(|(title, _)| title.clone()).collect();
    assert_eq!(one_after_another(&shelf).await, names);
    let author = shelf.get("authors").await["authors"][0]["id"].clone();
    let page = shelf.get(&format!("authors/{}", in_a_path(&author))).await;
    assert_eq!(titles(&page["books"]), expected, "{page}");
}

#[tokio::test]
async fn an_administrators_number_wins_everywhere() {
    let shelf = shelf(&[("Dawn", Some(1.0)), ("Dusk", Some(2.0)), ("Night", None)]).await;
    let page = series(&shelf).await;
    let id = page["books"][2]["id"].as_str().unwrap().to_owned();
    administers(&shelf).await;
    let path = format!("books/{id}/details/number");
    let sent = shelf.ask(&shelf.ann, "PUT", &path, json!({"value": 0.5})).await;
    assert_eq!(sent.status, 200, "{}", sent.body);
    let expected = ["Night", "Dawn", "Dusk"];
    let shown = titles(&series(&shelf).await["books"]);
    assert_eq!(
        shown,
        [
            ("Night".to_owned(), Some(0.5)),
            ("Dawn".to_owned(), Some(1.0)),
            ("Dusk".to_owned(), Some(2.0))
        ]
    );
    assert_eq!(one_after_another(&shelf).await, expected);
    shelf.put("Dawn.m4b", &told("Dawn", Some(3.0)));
    shelf.scan().await;
    assert_eq!(one_after_another(&shelf).await, ["Night", "Dusk", "Dawn"]);
}

#[tokio::test]
async fn books_an_administrator_puts_into_a_series_follow_by_title() {
    let shelf = shelf(&[]).await;
    for title in ["Tale 10", "Tale 2", "Tale 1"] {
        shelf.put(&format!("{title}.m4b"), &told_in(None, title, None));
    }
    shelf.scan().await;
    administers(&shelf).await;
    let books = shelf.get("books").await;
    for book in books["books"].as_array().unwrap() {
        let path = format!("books/{}/details/series", in_a_path(&book["id"]));
        let sent = shelf.ask(&shelf.ann, "PUT", &path, json!({"value": "Gathered"})).await;
        assert_eq!(sent.status, 200, "{}", sent.body);
    }
    let expected = ["Tale 1", "Tale 2", "Tale 10"];
    assert_eq!(titles(&series(&shelf).await["books"]), plain(&expected));
    assert_eq!(one_after_another(&shelf).await, expected);
    let author = shelf.get("authors").await["authors"][0]["id"].clone();
    let page = shelf.get(&format!("authors/{}", in_a_path(&author))).await;
    assert_eq!(titles(&page["books"]), plain(&expected));
}

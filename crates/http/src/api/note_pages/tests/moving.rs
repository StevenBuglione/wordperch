use axum::body::Body;
use axum::http::{Method, Request, header};
use serde_json::{Value, json};
use wordperch_contract::types::{NotePage, NotePageHistory};
use wordperch_core::zip;

use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, ORIGIN, World, cookie_of};
use super::super::super::{export, reader_data};
use super::desk::{PAGES, get, page, post, rewrite, words};
use crate::Tested;

async fn written(world: &World) {
    let quote = json!({"id": "q", "kind": "passage", "text": "The lantern swung.",
        "sources": [{"kind": "passage", "book": BOOK, "chapter": 2}]});
    let link = json!({"id": "l", "kind": "link", "fields": {"id": "page-kay"}});
    let tide = page("page-tide", Some(BOOK), &[words("b1", "One."), quote, link]);
    post(world, ANN, PAGES, &tide).await;
    post(world, ANN, PAGES, &page("page-kay", None, &[words("b1", "A keeper.")])).await;
    let path = format!("{PAGES}/page-tide/changes");
    post(world, ANN, &path, &rewrite("edit-one", "b1", "Two.")).await;
}

fn exported(world: &World, options: Value) -> Vec<(String, String)> {
    let options = serde_json::from_value(options).unwrap();
    let file = export::exported::<Tested>(&world.db, ANN, "Ann", 1_772_625_600, &options).unwrap();
    if !file.zip {
        return vec![(file.name, String::from_utf8(file.bytes).unwrap())];
    }
    let entries = zip::read(&file.bytes).unwrap().into_iter();
    entries
        .map(|(name, data)| (name, String::from_utf8(data).unwrap()))
        .collect()
}

fn named<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    let names: Vec<_> = files.iter().map(|(name, _)| name).collect();
    let found = files.iter().find(|(file, _)| file == name);
    &found.unwrap_or_else(|| panic!("{name} is not in {names:?}")).1
}

async fn import(world: &World, who: &str, archive: &str) -> Value {
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v2/me/import")
        .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(who)))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_LENGTH, archive.len())
        .body(Body::from(archive.to_owned()))
        .unwrap();
    let route = reader_data::route(&Method::POST, "me/import").unwrap();
    let reply = Box::pin(reader_data::serve(&world.api, request, route)).await.unwrap();
    let status = reply.status();
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    assert_eq!(status, 200, "{bytes:?}");
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn an_account_export_carries_pages_links_and_history_to_another_server() {
    let world = World::new();
    written(&world).await;
    let files = exported(&world, json!({}));
    assert!(named(&files, "README.txt").contains("notebook/      Your notebook's pages"));
    let tide = named(&files, "notebook/About page-tide.md");
    assert!(
        tide.contains("> The lantern swung.") && tide.contains("[[About page-kay]]"),
        "{tide}"
    );
    let archive = named(&files, "wordperch.json");

    let new = World::new();
    let report = import(&new, ANN, archive).await;
    assert_eq!(
        (&report["pages"], &report["alreadyHere"]),
        (&json!(2), &json!(0)),
        "{report}"
    );
    let path = format!("{PAGES}/page-tide");
    let (old, moved): (NotePage, NotePage) = (get(&world, ANN, &path).await, get(&new, ANN, &path).await);
    assert_eq!(moved, old);
    assert_eq!(moved.links[0].title, "About page-kay");
    let changes = format!("{path}/changes");
    let (old, moved): (NotePageHistory, NotePageHistory) =
        (get(&world, ANN, &changes).await, get(&new, ANN, &changes).await);
    assert_eq!(moved, old);
    let undo = format!("me/notebook/changes/{}/undo", moved.changes[0].id);
    assert_eq!(super::desk::send(&new, ANN, Method::POST, &undo, None).await.0, 200);
    let read: NotePage = get(&new, ANN, &path).await;
    assert_eq!(read.blocks[0].text, "One.");
    assert_eq!(import(&new, ANN, archive).await["pages"], 0);

    let report = import(&world, BOB, archive).await;
    assert_eq!(report["pages"], 2, "a copy for another reader of the same server");
    let read: NotePage = get(&world, ANN, &path).await;
    assert_eq!(read.blocks[0].text, "Two.");
}

#[tokio::test]
async fn each_export_choice_says_what_it_does_with_pages() {
    let world = World::new();
    let empty = exported(&world, json!({"format": "json"}));
    assert!(!empty[0].1.contains("notebook"), "{}", empty[0].1);
    written(&world).await;
    let vault = exported(&world, json!({"format": "markdown", "folder": "Vault"}));
    let names: Vec<_> = vault.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["Vault/Notebook/About page-kay.md", "Vault/Notebook/About page-tide.md"]
    );
    let without = exported(&world, json!({"notes": false}));
    assert!(!without.iter().any(|(name, _)| name.starts_with("notebook/")));
    let one = exported(&world, json!({"format": "json", "book": BOOK}));
    let one: Value = serde_json::from_str(&one[0].1).unwrap();
    let pages = one["notebook"]["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0]["id"], "page-tide");
}

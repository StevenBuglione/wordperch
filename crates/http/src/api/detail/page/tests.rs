use super::*;
use crate::api::prepare::contents::tests::Prepared;

#[test]
fn titles_and_sorts_enrichments() {
    assert_eq!(field_title("chapter_recap"), "Chapter recap");
    assert_eq!(field_title(""), "");
    assert_eq!(category("chapter_RECAP", Language::English), "Chapter recap");
    assert_eq!(category("main_characters", Language::Spanish), "Los personajes");
    assert_eq!(category("quiz", Language::English), "Chapter quiz");
    assert_eq!(category("themes", Language::Spanish), "Guía del libro");
}

#[tokio::test]
async fn a_book_prepared_earlier_lists_the_names_its_file_gives() {
    let kept = Prepared::earlier("harbour-nav.epub").unwrap();
    let before = kept.everything().unwrap();
    let mut book = cinema_book("book", "The Harbour Wall", "Books", None, String::new());
    book.edition_id = Some(kept.edition.clone());
    book.section_href = Some("text/ch-2-3.xhtml".to_owned());
    book.offset = 5000;
    let mut detail = load_book_detail::<crate::Tested>(&kept.db, "ann", book, true).unwrap();
    let plain = serde_json::to_value(&detail.sections).unwrap();
    assert!(plain.as_array().unwrap().iter().all(|s| s.get("title").is_none()));
    names::name(&kept.server, &mut detail).await;

    let sent = serde_json::to_value(&detail).unwrap();
    let named: Vec<(Option<&str>, Option<i64>)> = sent["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["title"].as_str(), s["depth"].as_i64()))
        .collect();
    assert_eq!(
        named,
        [
            (Some("Cover"), Some(0)),
            (None, None),
            (Some("Part One: The Outer Wall"), Some(0)),
            (Some("Salt & Rope"), Some(1)),
            (Some("The Bell"), Some(1)),
            (Some("Night Watch"), Some(1)),
            (None, None),
            (Some("Morning"), Some(1)),
            (None, None),
        ]
    );
    assert_eq!(sent["contents"].as_array().unwrap().len(), 9);
    assert_eq!(sent["contents"][4]["title"], "The Tern");
    assert_eq!(sent["contents"][4]["href"], "text/ch-2-3.xhtml");
    assert!(sent["contents"][4]["offset"].as_i64().unwrap() > 1000);
    assert_eq!(sent["book"]["chapterTitle"], "The Tern");
    let mut unnamed = sent["sections"].clone();
    for section in unnamed.as_array_mut().unwrap() {
        let section = section.as_object_mut().unwrap();
        section.remove("title");
        section.remove("depth");
    }
    assert_eq!(unnamed, plain, "only the names are new");
    let mut after = kept.everything().unwrap();
    after.retain(|row| !row.starts_with("reading_chapter"));
    assert_eq!(after, before);
}

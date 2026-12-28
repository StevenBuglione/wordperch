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
    let opened: Vec<usize> = (0..9)
        .filter(|at| sent["sections"][at]["opening"].is_string())
        .collect();
    assert_eq!(opened, [6, 8], "the two long files that the book doesn't name");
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
        section.remove("opening");
    }
    assert_eq!(unnamed, plain, "only the names are new");
    let mut after = kept.everything().unwrap();
    after.retain(|row| !row.starts_with("reading_chapter"));
    assert_eq!(after, before);
}

#[tokio::test]
async fn a_book_without_names_or_numbers_tells_how_each_section_begins() {
    let kept = Prepared::earlier("plain.epub").unwrap();
    let detail = |can_read| {
        let mut book = cinema_book("book", "The Harbour Wall", "Books", None, String::new());
        book.edition_id = Some(kept.edition.clone());
        load_book_detail::<crate::Tested>(&kept.db, "ann", book, can_read).unwrap()
    };
    let mut open = detail(true);
    names::name(&kept.server, &mut open).await;
    let sent = serde_json::to_value(&open.sections).unwrap();
    let sections = sent.as_array().unwrap();
    assert_eq!(sections[0]["picture"], true);
    assert!(sections[0].get("opening").is_none());
    for section in &sections[1..] {
        let words = section["opening"].as_str().unwrap();
        assert!((3..=49).contains(&words.chars().count()), "{words}");
        assert!(section.get("picture").is_none());
        assert!(section.get("title").is_none());
    }

    std::fs::remove_dir_all(kept.server.prepare.dirs.originals()).unwrap();
    let mut again = detail(true);
    names::name(&kept.server, &mut again).await;
    assert_eq!(serde_json::to_value(&again.sections).unwrap(), sent);

    let mut shut = detail(false);
    names::name(&kept.server, &mut shut).await;
    let told = serde_json::to_value(&shut.sections).unwrap();
    assert!(told.as_array().unwrap().iter().all(|s| s.get("opening").is_none()));
}

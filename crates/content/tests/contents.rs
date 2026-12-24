use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wordperch_content::contents::{Contents, MAX_DEPTH, MAX_ENTRIES, MAX_TITLE};
use wordperch_content::{ebooks, epub};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn book(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn rows(contents: &Contents) -> Vec<(String, u8, String, usize)> {
    contents
        .entries()
        .iter()
        .map(|e| (e.title.clone(), e.depth, e.href.clone(), e.offset))
        .collect()
}

fn opening(path: &Path, href: &str, offset: usize) -> Outcome<String> {
    let publication = epub::extract(path)?;
    let resource = publication
        .resources
        .iter()
        .find(|r| r.href == href)
        .ok_or("no such section")?;
    let units: Vec<u16> = resource.text.encode_utf16().skip(offset).take(11).collect();
    Ok(String::from_utf16_lossy(&units))
}

fn harbour(name: &str) -> Outcome<()> {
    let path = book(name);
    let read = epub::contents(&path)?;
    let titles: Vec<(&str, u8, &str)> = read
        .entries()
        .iter()
        .map(|e| (e.title.as_str(), e.depth, e.href.as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            ("Cover", 0, "text/cover.xhtml"),
            ("Part One: The Outer Wall", 0, "text/part-1.xhtml"),
            ("Salt & Rope", 1, "text/ch-1.xhtml"),
            ("The Bell", 1, "text/ch-2-3.xhtml"),
            ("The Tern", 1, "text/ch-2-3.xhtml"),
            ("Part Two", 0, "text/ch-4.xhtml"),
            ("Night Watch", 1, "text/ch-4.xhtml"),
            ("Morning", 1, "text/ch-5.xhtml"),
            ("Tide Tables", 0, "text/notes.xhtml"),
        ],
        "{name}"
    );
    for entry in read.entries().iter().filter(|e| e.offset > 0) {
        let opening = opening(&path, &entry.href, entry.offset)?;
        assert!(
            opening.starts_with(&entry.title),
            "{name}: {opening:?} for {}",
            entry.title
        );
    }
    let name_of = |href: &str| read.name_of(&format!("text/{href}")).map(|e| e.title.as_str());
    assert_eq!(name_of("dedication.xhtml"), None);
    assert_eq!(name_of("ch-2-3.xhtml"), Some("The Bell"));
    assert_eq!(name_of("ch-4.xhtml"), Some("Night Watch"));
    assert_eq!(name_of("ch-4b.xhtml"), None);
    assert_eq!(name_of("notes.xhtml"), None);
    assert_eq!(
        read.at("text/ch-4b.xhtml", 40).map(|e| e.title.as_str()),
        Some("Night Watch")
    );
    Ok(())
}

#[test]
fn an_epub_3_navigation_document_gives_names_places_and_depth() {
    harbour("contents/harbour-nav.epub").unwrap();
}

#[test]
fn an_epub_2_control_file_gives_the_same() {
    harbour("contents/harbour-ncx.epub").unwrap();
}

#[test]
fn an_empty_navigation_document_falls_back_to_the_control_file() {
    harbour("contents/harbour-both.epub").unwrap();
}

#[test]
fn books_without_useful_names_get_none() {
    for name in ["contents/plain.epub", "contents/all-chapter.epub"] {
        assert!(epub::contents(&book(name)).unwrap().is_empty(), "{name}");
    }
    let named = epub::contents(&book("contents/file-names.epub")).unwrap();
    let titles: Vec<&str> = named.entries().iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["Preface", "1984"]);
}

#[test]
fn a_hostile_table_of_contents_is_limited_and_never_stops_the_book() {
    let path = book("contents/hostile.epub");
    assert_eq!(epub::extract(&path).unwrap().resources.len(), 8);
    let begun = Instant::now();
    let read = epub::contents(&path).unwrap();
    assert!(begun.elapsed() < Duration::from_secs(20), "{:?}", begun.elapsed());
    assert!(read.entries().len() <= MAX_ENTRIES);
    for entry in read.entries() {
        assert!(entry.depth <= MAX_DEPTH);
        assert!(entry.title.encode_utf16().count() <= MAX_TITLE);
        assert!(!entry.title.chars().any(char::is_control), "{:?}", entry.title);
        assert!(entry.href.starts_with('p') || entry.href.starts_with("text/p"));
    }
    let titles: Vec<&str> = read.entries().iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles[0], "alert(1)Bold Option<T>");
    assert_eq!(titles[1], "Leftright a b");
    for lost in ["Outside", "Web", "Script", "Bad path"] {
        assert!(!titles.contains(&lost), "{lost}");
    }
    for kept in ["Bad fragment", "Missing place", "Deep"] {
        assert!(titles.contains(&kept), "{kept}");
    }
}

#[test]
fn a_kepub_reads_like_the_epub_it_was_made_from() {
    let dir = tempfile::tempdir().unwrap();
    let made = dir.path().join("book.epub");
    ebooks::convert(&book("ebooks/orchard.kepub.epub"), ebooks::Format::Kepub, &made).unwrap();
    let kobo = epub::contents(&made).unwrap();
    let plain = epub::contents(&book("ebooks/orchard.epub")).unwrap();
    assert_eq!(rows(&kobo), rows(&plain));
    let titles: Vec<String> = rows(&plain).into_iter().map(|r| r.0).collect();
    assert_eq!(titles, ["The gate", "The well", "The ladder"]);
}

fn fb2(name: &str) -> Outcome<Vec<(String, u8, String)>> {
    let dir = tempfile::tempdir()?;
    let made = dir.path().join("book.epub");
    ebooks::convert(&book(name), ebooks::Format::Fb2, &made)?;
    let read = epub::headings(&made)?;
    for entry in read.entries() {
        let opening = opening(&made, &entry.href, entry.offset)?;
        let first: String = entry.title.chars().take(4).collect();
        assert!(opening.starts_with(&first), "{opening:?} for {}", entry.title);
    }
    Ok(rows(&read).into_iter().map(|(t, d, h, _)| (t, d, h)).collect())
}

#[test]
fn an_fb2_gives_its_own_section_titles_and_never_an_invented_one() {
    let row = |t: &str, d, h: &str| (t.to_owned(), d, format!("text/{h}.xhtml"));
    assert_eq!(
        fb2("contents/nested.fb2").unwrap(),
        [
            row("Part One The Outer Wall", 0, "chapter-001"),
            row("Salt", 1, "chapter-001"),
            row("Rope", 1, "chapter-001"),
            row("Morning", 0, "chapter-003"),
        ]
    );
    assert_eq!(
        fb2("ebooks/lighthouse.fb2").unwrap(),
        [
            row("Winter", 0, "chapter-001"),
            row("The storm", 1, "chapter-001"),
            row("Spring and the boats", 0, "chapter-002"),
            row("Notes", 0, "notes"),
        ]
    );
}

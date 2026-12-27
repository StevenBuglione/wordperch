#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use wordperch_content::epub;
use wordperch_intelligence_api::rules::scope::ask_scope;
use wordperch_intelligence_api::rules::xray::xray_index;

#[derive(Deserialize)]
struct Novels {
    books: Vec<Novel>,
}

#[derive(Deserialize)]
struct Novel {
    gutenberg: u32,
    title: String,
    people: Vec<Vec<String>>,
}

struct Counted<'a> {
    right: usize,
    missed: Vec<&'a str>,
    others: Vec<&'a str>,
}

fn novels() -> Vec<Novel> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/main-people.json");
    serde_json::from_str::<Novels>(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .books
}

fn listed_in(sections: &[(String, String)], kind: &str) -> Vec<(String, i32)> {
    let (last, text) = sections.last().unwrap();
    let end = i32::try_from(text.encode_utf16().count()).unwrap();
    let scope = ask_scope(sections, &HashMap::new(), Some((last, end)), &[]).unwrap();
    xray_index(&scope, "book", None, None, None)
        .unwrap()
        .entries
        .into_iter()
        .filter(|entry| entry.kind == kind)
        .map(|entry| (entry.name, entry.total))
        .collect()
}

fn count<'a>(expected: &'a [Vec<String>], listed: &'a [(String, i32)]) -> Counted<'a> {
    let mut taken: HashSet<&str> = HashSet::new();
    let mut missed = Vec::new();
    for names in expected {
        let found: Vec<&str> = listed
            .iter()
            .map(|(name, _)| name.as_str())
            .filter(|name| names.iter().any(|own| own == name))
            .collect();
        if found.is_empty() {
            missed.extend(names.first().map(String::as_str));
        }
        taken.extend(found);
    }
    Counted {
        right: expected.len() - missed.len(),
        missed,
        others: listed
            .iter()
            .map(|(name, _)| name.as_str())
            .filter(|name| !taken.contains(name))
            .collect(),
    }
}

fn file_of(folder: &Path, number: u32) -> Option<PathBuf> {
    let own = [format!("pg{number}.epub"), format!("pg{number}-")];
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            path.extension().is_some_and(|kind| kind == "epub") && own.iter().any(|start| name.starts_with(start))
        })
        .collect();
    files.sort();
    files.into_iter().next()
}

#[test]
fn a_person_is_right_under_any_of_their_names_and_the_rest_is_shown() {
    let names = |all: &[&str]| all.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
    let expected = [
        names(&["Wren", "Wren Hale"]),
        names(&["Tobias", "Tobias Finch"]),
        names(&["Mrs. Finch"]),
    ];
    let listed = [("Wren Hale", 9), ("Wren", 4), ("Saltmere", 3), ("Mrs. Finch", 2)].map(|(n, t)| (n.to_owned(), t));
    let counted = count(&expected, &listed);
    assert_eq!(counted.right, 2);
    assert_eq!(counted.missed, ["Tobias"]);
    assert_eq!(counted.others, ["Saltmere"]);
}

#[test]
fn every_novel_on_the_list_names_each_person_once() {
    let books = novels();
    assert!(books.len() >= 5);
    for book in books {
        assert!(book.people.len() >= 10, "{}", book.title);
        let mut names: Vec<&String> = book.people.iter().flatten().collect();
        let all = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all, "{}", book.title);
    }
}

fn sections_of(file: &Path) -> Option<Vec<(String, String)>> {
    let book = epub::extract(file).ok()?;
    let sections: Vec<(String, String)> = book
        .texts()
        .map(|(href, text)| (href.to_owned(), text.to_owned()))
        .collect();
    (!sections.is_empty()).then_some(sections)
}

#[test]
#[ignore = "reads the public-domain novels in the folder WORDPERCH_NOVELS names"]
fn nine_of_ten_main_people_are_found_in_every_novel() {
    let folder = PathBuf::from(std::env::var_os("WORDPERCH_NOVELS").unwrap());
    assert!(folder.is_dir(), "{} is not a folder", folder.display());
    let (mut sheet, mut short) = (String::new(), Vec::new());
    for book in novels() {
        let Some(sections) = file_of(&folder, book.gutenberg).and_then(|file| sections_of(&file)) else {
            short.push(format!("{}: no pg{}.epub to read", book.title, book.gutenberg));
            continue;
        };
        let listed = listed_in(&sections, "person");
        let counted = count(&book.people, &listed);
        let told = |(name, total): &(String, i32)| format!("{name} {total}");
        let whole: Vec<String> = listed.iter().map(told).collect();
        let places: Vec<String> = listed_in(&sections, "place").iter().map(told).collect();
        writeln!(
            sheet,
            "{}: {} of {} found\n  missed: {}\n  other names: {}\n  whole list: {}\n  places: {}\n",
            book.title,
            counted.right,
            book.people.len(),
            counted.missed.join(", "),
            counted.others.join(", "),
            whole.join(", "),
            places.join(", "),
        )
        .unwrap();
        if counted.right * 10 < book.people.len() * 9 {
            short.push(format!("{}: {} of {}", book.title, counted.right, book.people.len()));
        }
    }
    std::fs::write(folder.join("main-people.txt"), &sheet).unwrap();
    assert!(short.is_empty(), "{}\n\n{sheet}", short.join("\n"));
}

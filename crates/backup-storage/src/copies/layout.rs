use std::collections::BTreeMap;

use wordperch_backup_storage_api::{FOLDER, Stored};
use wordperch_crypto::tokens::to_hex;

const ID: usize = 32;
const DIGEST: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape<'a> {
    Book,
    Database(&'a str),
    Record(&'a str),
}

pub(crate) fn new_id() -> Option<String> {
    let mut id = [0; ID / 2];
    wordperch_crypto::random(&mut id).ok()?;
    Some(to_hex(&id))
}

fn hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) fn is_id(text: &str) -> bool {
    hex(text, ID)
}

pub(super) fn folder(set: &str) -> String {
    format!("{FOLDER}{set}/")
}

pub(super) fn book(set: &str, name: &str) -> String {
    format!("{FOLDER}{set}/books/{name}")
}

pub(super) fn database(set: &str, copy: &str) -> String {
    format!("{FOLDER}{set}/copies/{copy}/database")
}

pub(super) fn record(set: &str, copy: &str) -> String {
    format!("{FOLDER}{set}/copies/{copy}/complete")
}

pub(super) fn set_of(name: &str) -> Option<&str> {
    let (set, _) = name.strip_prefix(FOLDER)?.split_once('/')?;
    is_id(set).then_some(set)
}

pub(super) fn shape<'a>(set: &str, name: &'a str) -> Option<Shape<'a>> {
    let rest = name.strip_prefix(FOLDER)?.strip_prefix(set)?.strip_prefix('/')?;
    if let Some(book) = rest.strip_prefix("books/") {
        return hex(book, DIGEST).then_some(Shape::Book);
    }
    let (copy, file) = rest.strip_prefix("copies/")?.split_once('/')?;
    match file {
        "database" if is_id(copy) => Some(Shape::Database(copy)),
        "complete" if is_id(copy) => Some(Shape::Record(copy)),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub(super) struct Held(BTreeMap<String, Stored>);

impl Held {
    pub(super) fn new(files: Vec<Stored>) -> Self {
        Self(files.into_iter().map(|file| (file.name.clone(), file)).collect())
    }

    pub(super) fn get(&self, name: &str) -> Option<&Stored> {
        self.0.get(name)
    }

    pub(super) fn size(&self, name: &str) -> Option<u64> {
        self.get(name).map(|file| file.size)
    }

    pub(super) fn remove(&mut self, name: &str) {
        self.0.remove(name);
    }

    pub(super) fn files(&self) -> impl Iterator<Item = &Stored> {
        self.0.values()
    }

    pub(super) fn records(&self, set: &str) -> Vec<String> {
        self.files()
            .filter_map(|file| match shape(set, &file.name)? {
                Shape::Record(copy) => Some(copy.to_owned()),
                Shape::Book | Shape::Database(_) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_names_wordperch_gives_are_its_own() {
        let (set, copy, digest) = ("a".repeat(32), "0".repeat(32), "f".repeat(64));
        assert_eq!(shape(&set, &book(&set, &digest)), Some(Shape::Book));
        assert_eq!(shape(&set, &database(&set, &copy)), Some(Shape::Database(&copy)));
        assert_eq!(shape(&set, &record(&set, &copy)), Some(Shape::Record(&copy)));
        let other = "b".repeat(32);
        for name in [
            book(&other, &digest),
            book(&set, &digest.to_uppercase()),
            book(&set, "holiday.jpg"),
            format!("{}.old", book(&set, &digest)),
            format!("{}/x", book(&set, &digest)),
            format!("{}/more", record(&set, &copy)),
            record(&set, "latest"),
            record(&set, &format!("{copy}/..")),
            format!("{FOLDER}{set}{set}/books/{digest}"),
            format!("{FOLDER}{set}/readme.txt"),
            format!("photos/{FOLDER}{set}/books/{digest}"),
            FOLDER.to_owned(),
            String::new(),
        ] {
            assert_eq!(shape(&set, &name), None, "{name}");
        }
        assert_eq!(set_of(&record(&set, &copy)), Some(set.as_str()));
        for name in [
            "wordperch-backups/check-1",
            "wordperch-backups/x/books/y",
            "holiday/a/b",
        ] {
            assert_eq!(set_of(name), None, "{name}");
        }
    }
}

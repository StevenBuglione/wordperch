#![expect(
    clippy::unwrap_used,
    clippy::wildcard_enum_match_arm,
    reason = "an example that cannot be read or run fails its test"
)]

mod changing;
mod examples;
mod hostile;
mod library;
mod sunday;
mod suspects;
mod turned;
mod widened;

use workspace_hack as _;

use wordperch_creations::Creations as Made;
use wordperch_creations_api::run::Change;
use wordperch_creations_api::{Creation, Creations as _};

pub(crate) const FILES: [(&str, &str); 14] = [
    (
        "morning-line",
        include_str!("../../../../tests/fixtures/creations/morning-line.json"),
    ),
    (
        "nearly-done",
        include_str!("../../../../tests/fixtures/creations/nearly-done.json"),
    ),
    (
        "year-of-books",
        include_str!("../../../../tests/fixtures/creations/year-of-books.json"),
    ),
    (
        "writers-i-like",
        include_str!("../../../../tests/fixtures/creations/writers-i-like.json"),
    ),
    (
        "waited-long",
        include_str!("../../../../tests/fixtures/creations/waited-long.json"),
    ),
    (
        "sunday-pick",
        include_str!("../../../../tests/fixtures/creations/sunday-pick.json"),
    ),
    (
        "suspects",
        include_str!("../../../../tests/fixtures/creations/suspects.json"),
    ),
    (
        "word-cards",
        include_str!("../../../../tests/fixtures/creations/word-cards.json"),
    ),
    (
        "book-club",
        include_str!("../../../../tests/fixtures/creations/book-club.json"),
    ),
    (
        "journey",
        include_str!("../../../../tests/fixtures/creations/journey.json"),
    ),
    (
        "found-twice",
        include_str!("../../../../tests/fixtures/creations/found-twice.json"),
    ),
    (
        "reading-order",
        include_str!("../../../../tests/fixtures/creations/reading-order.json"),
    ),
    (
        "keep-finished",
        include_str!("../../../../tests/fixtures/creations/keep-finished.json"),
    ),
    (
        "reading-diary",
        include_str!("../../../../tests/fixtures/creations/reading-diary.json"),
    ),
];

pub(crate) fn message(text: &str, book: Option<&str>) -> Change {
    Change::Message {
        text: text.to_owned(),
        book: book.map(str::to_owned),
    }
}

pub(crate) fn file(name: &str) -> &'static str {
    FILES.iter().find(|(known, _)| *known == name).unwrap().1
}

pub(crate) fn made(name: &str) -> Creation {
    Made::read(file(name)).unwrap()
}

use wordperch_creations_api::Need;
use wordperch_creations_api::format::{Fields, Kind, Source};

type Known = &'static [(&'static str, Kind, Need)];

const BOOKS: Known = &[
    ("book", Kind::Book, Need::Books),
    ("title", Kind::Text, Need::Books),
    ("author", Kind::Text, Need::Books),
    ("series", Kind::Text, Need::Books),
    ("format", Kind::Text, Need::Books),
    ("language", Kind::Text, Need::Books),
    ("pages", Kind::Number, Need::Books),
    ("words", Kind::Number, Need::Books),
    ("minutes", Kind::Number, Need::Books),
    ("added", Kind::Date, Need::Books),
    ("title-key", Kind::Text, Need::Books),
    ("author-key", Kind::Text, Need::Books),
    ("shelf-place", Kind::Number, Need::Books),
    ("state", Kind::Text, Need::Reading),
    ("percent", Kind::Number, Need::Reading),
    ("finished", Kind::Date, Need::Reading),
];

const WRITTEN: Known = &[
    ("book", Kind::Book, Need::Notes),
    ("chapter", Kind::Chapter, Need::Notes),
    ("quote", Kind::Quote, Need::Notes),
    ("note", Kind::Text, Need::Notes),
    ("made", Kind::Date, Need::Notes),
];

const WORDS: Known = &[
    ("word", Kind::Text, Need::Reading),
    ("meaning", Kind::Text, Need::Reading),
    ("sentence", Kind::Quote, Need::Reading),
    ("book", Kind::Book, Need::Reading),
    ("made", Kind::Date, Need::Reading),
];

const CHAPTERS: Known = &[
    ("chapter", Kind::Chapter, Need::Passages),
    ("name", Kind::Text, Need::Passages),
    ("book", Kind::Book, Need::Passages),
];

const NAMED: Known = &[
    ("name", Kind::Text, Need::Passages),
    ("chapter", Kind::Chapter, Need::Passages),
    ("first-seen", Kind::Number, Need::Passages),
    ("times", Kind::Number, Need::Passages),
    ("book", Kind::Book, Need::Passages),
];

const PASSAGES: Known = &[
    ("text", Kind::Quote, Need::Passages),
    ("chapter", Kind::Chapter, Need::Passages),
    ("book", Kind::Book, Need::Passages),
];

const CHAPTER_DONE: Known = &[
    ("book", Kind::Book, Need::Reading),
    ("chapter", Kind::Chapter, Need::Reading),
];
const BOOK_DONE: Known = &[("book", Kind::Book, Need::Reading)];
const BOOK_ADDED: Known = &[("book", Kind::Book, Need::Books)];
const QUIZ_DONE: Known = &[
    ("book", Kind::Book, Need::Reading),
    ("correct", Kind::Number, Need::Reading),
    ("total", Kind::Number, Need::Reading),
];
const WORD: Known = &[
    ("word", Kind::Text, Need::Reading),
    ("meaning", Kind::Text, Need::Reading),
    ("sentence", Kind::Quote, Need::Reading),
    ("book", Kind::Book, Need::Reading),
    ("chapter", Kind::Chapter, Need::Reading),
];

fn of(source: &Source) -> Option<Known> {
    match source {
        Source::Books => Some(BOOKS),
        Source::Highlights | Source::Notes => Some(WRITTEN),
        Source::Words => Some(WORDS),
        Source::Chapters => Some(CHAPTERS),
        Source::People | Source::Places => Some(NAMED),
        Source::Passages => Some(PASSAGES),
        Source::List(_) => None,
    }
}

fn plain(known: Known) -> Fields {
    known
        .iter()
        .map(|(name, kind, _)| ((*name).to_owned(), *kind))
        .collect()
}

pub(crate) fn fields(source: &Source) -> Option<Fields> {
    of(source).map(plain)
}

pub(crate) fn need(source: &Source) -> Option<Need> {
    of(source).and_then(|known| known.first()).map(|(_, _, need)| *need)
}

pub(crate) fn reads_reading(field: &str) -> bool {
    BOOKS
        .iter()
        .any(|(name, _, need)| *name == field && *need == Need::Reading)
}

pub(crate) const FINISHED: &str = "book.finished";

pub(crate) const EVENTS: [&str; 7] = [
    FINISHED,
    "chapter.completed",
    "highlight.created",
    "note.created",
    "quiz.completed",
    "book.added",
    "word.looked-up",
];

fn event(kind: &str) -> Option<Known> {
    Some(match kind {
        FINISHED => BOOK_DONE,
        "chapter.completed" => CHAPTER_DONE,
        "highlight.created" | "note.created" => WRITTEN,
        "quiz.completed" => QUIZ_DONE,
        "book.added" => BOOK_ADDED,
        "word.looked-up" => WORD,
        _ => return None,
    })
}

pub(crate) fn event_fields(kind: &str) -> Option<Fields> {
    event(kind).map(plain)
}

pub(crate) fn event_need(kind: &str) -> Option<Need> {
    event(kind).and_then(|known| known.first()).map(|(_, _, need)| *need)
}

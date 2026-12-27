use serde_json::{Value, json};
use wordperch_notebook_api::OtherLine;

use super::ask::{list, object};
use crate::model::clip;

pub(super) const HEADING: &str = "Lines they kept from other books";
const LINE: usize = 240;
const QUOTE: usize = 500;

const ACROSS: &str = "- across: a note in your answer that belongs with one of the lines they kept from other books, \
because both are about the same thing or one answers the other. note is the note's number such as n1, and it needs a \
quote or a scrap that quotes the book. line is the line's number such as o1. why is one plain sentence to the reader \
that says what the two have in common or where they differ, from what both say and nothing else. At most two. Leave \
the list empty when the likeness is only a word. Never mention another book or anyone in it anywhere else in your \
answer.";

pub(super) fn instructions(lines: &[OtherLine]) -> Option<String> {
    (!lines.is_empty()).then(|| ACROSS.to_owned())
}

pub(super) fn line(at: usize, line: &OtherLine) -> String {
    let (title, quote) = (clip(&line.title, LINE), clip(&line.side.quote, QUOTE));
    let noted = if line.text.is_empty() {
        String::new()
    } else {
        format!(" The note: {}", clip(&line.text, LINE))
    };
    format!("o{at} (from {title}){noted} The book: \"{quote}\"")
}

pub(super) fn field(lines: &[OtherLine]) -> Option<(&'static str, Value)> {
    let text = json!({"type": "string"});
    let pair = object(&[("note", text.clone()), ("line", text.clone()), ("why", text)]);
    (!lines.is_empty()).then(|| ("across", list(&pair)))
}

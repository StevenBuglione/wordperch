use serde_json::{Value, json};
use wordperch_notebook_api::Wonder;

use super::ask::{list, numbered, object};
use crate::model::clip;

const LINE: usize = 240;

const EXTRAS: [&str; 2] = ["chapter_question", "settled"];

const SETTLED: &str = "- settled: only for a thought under What they thought about earlier chapters that the passages \
have settled since. question is its number such as w1. text is one plain sentence saying what the book says now. Never \
say whether they were right or wrong. quote is the exact words that settle it, from a later chapter than the one they \
were asked about, and is required. Leave the list empty when nothing is settled, which is usual.";

fn asked(chapter: i64) -> String {
    format!(
        "- chapter_question: one quiet question about chapter {chapter}, which they have finished, or every text in it \
         empty. Ask what they make of someone or something in that chapter that can honestly be seen two ways. It is \
         never a test, has no right answer, and gives nothing away. choices are exactly two short answers, at most \
         eight words each, that a careful reader could equally give. after says what they thought if they chose it, \
         speaking to them, without a full stop, so that it can follow the words After chapter {chapter} later on, as \
         in: you believed the captain. quote is the words of chapter {chapter} the question is about, copied exactly \
         from a passage marked with that chapter. Leave the texts empty if nothing in the chapter is open."
    )
}

pub(super) const fn extras(wonder: &Wonder) -> &'static [&'static str] {
    if wonder.chapter.is_none() && wonder.unsettled.is_empty() {
        &[]
    } else {
        &EXTRAS
    }
}

pub(super) fn instructions(wonder: &Wonder) -> impl Iterator<Item = String> {
    let settled = (!wonder.unsettled.is_empty()).then(|| SETTLED.to_owned());
    wonder.chapter.map(asked).into_iter().chain(settled)
}

pub(super) fn thoughts(wonder: &Wonder) -> String {
    numbered(&wonder.unsettled, |at, thought| {
        format!(
            "w{at} (chapter {}) {} They chose: {}",
            thought.chapter,
            clip(&thought.text, LINE),
            clip(&thought.chosen, LINE)
        )
    })
}

pub(super) fn fields(wonder: &Wonder) -> Vec<(&'static str, Value)> {
    let text = json!({"type": "string"});
    let mut fields = Vec::new();
    if wonder.chapter.is_some() {
        let choice = object(&[("text", text.clone()), ("after", text.clone())]);
        let question = object(&[
            ("text", text.clone()),
            ("choices", list(&choice)),
            ("quote", text.clone()),
        ]);
        fields.push(("chapter_question", question));
    }
    if !wonder.unsettled.is_empty() {
        let settled = object(&[("question", text.clone()), ("text", text.clone()), ("quote", text)]);
        fields.push(("settled", list(&settled)));
    }
    fields
}

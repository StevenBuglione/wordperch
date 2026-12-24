use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordperch_contract::types::{
    NoteBlockInput, NoteChangeBlock, NoteInsertBlock, NoteOperation, NoteRemoveBlock, NoteSource, NoteSpan,
};
use wordperch_core::utf16;
use wordperch_notebook_api::{Draft, NewPage, Operation, PAGE_LINK, PageEdit, Place, Step};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) page: String,
    pub(crate) title: String,
    pub(crate) called: Vec<String>,
}

impl Target {
    pub(crate) const fn new(page: String, title: String) -> Self {
        Self {
            page,
            title,
            called: Vec::new(),
        }
    }
}

pub(crate) struct Words {
    pub(crate) kind: &'static str,
    pub(crate) text: String,
    pub(crate) fields: BTreeMap<String, Value>,
    pub(crate) spans: Vec<NoteSpan>,
    pub(crate) sources: Vec<NoteSource>,
    pub(crate) places: Vec<Place>,
}

impl Words {
    pub(crate) const fn new(kind: &'static str, text: String) -> Self {
        Self {
            kind,
            text,
            fields: BTreeMap::new(),
            spans: Vec::new(),
            sources: Vec::new(),
            places: Vec::new(),
        }
    }

    pub(crate) fn link(target: &Target) -> Self {
        let mut link = Self::new("link", target.title.clone());
        link.fields.insert("id".to_owned(), json!(target.page));
        link
    }
}

pub(crate) struct Steps {
    place: Place,
    steps: Vec<Step>,
}

impl Steps {
    pub(crate) const fn new(place: Place) -> Self {
        Self {
            place,
            steps: Vec::new(),
        }
    }

    pub(crate) fn make(&mut self, target: &Target, kind: &str, book: &str) {
        self.steps.push(Step::Make(NewPage {
            id: Some(target.page.clone()),
            title: target.title.clone(),
            kind: Some(kind.to_owned()),
            book: Some(book.to_owned()),
            layout: None,
            blocks: Vec::new(),
            places: vec![self.place.clone()],
        }));
    }

    pub(crate) fn open(&mut self, page: &str, revision: i64) {
        if !self.steps.iter().any(|step| id(step) == page) {
            self.steps.push(Step::Edit(PageEdit {
                page: page.to_owned(),
                revision,
                operations: Vec::new(),
            }));
        }
    }

    pub(crate) fn add(&mut self, page: &str, block: &str, words: Words, after: Option<&str>) {
        let mut places = words.places;
        places.insert(0, self.place.clone());
        let input = NoteBlockInput {
            id: Some(block.to_owned()),
            kind: words.kind.to_owned(),
            text: words.text,
            depth: None,
            fields: some(words.fields, BTreeMap::is_empty),
            spans: some(words.spans, Vec::is_empty),
            sources: some(words.sources, Vec::is_empty),
        };
        match self.steps.iter_mut().find(|step| id(step) == page) {
            Some(Step::Make(new)) => new.blocks.push(Draft { block: input, places }),
            Some(Step::Edit(edit)) => edit.operations.push(Operation {
                operation: NoteOperation::Insert(NoteInsertBlock {
                    r#type: "insert".to_owned(),
                    block: input,
                    after: after.map(str::to_owned),
                    before: None,
                }),
                places,
            }),
            Some(Step::Delete(_)) | None => {}
        }
    }

    pub(crate) fn remove(&mut self, page: &str, block: &str) {
        if let Some(Step::Edit(edit)) = self.steps.iter_mut().find(|step| id(step) == page) {
            edit.operations.push(Operation {
                operation: NoteOperation::Remove(NoteRemoveBlock {
                    r#type: "remove".to_owned(),
                    block: block.to_owned(),
                }),
                places: Vec::new(),
            });
        }
    }

    pub(crate) fn change(&mut self, page: &str, block: &str, words: Words) {
        let places = vec![self.place.clone()];
        if let Some(Step::Edit(edit)) = self.steps.iter_mut().find(|step| id(step) == page) {
            edit.operations.push(Operation {
                operation: NoteOperation::Change(NoteChangeBlock {
                    r#type: "change".to_owned(),
                    block: block.to_owned(),
                    kind: None,
                    text: Some(words.text),
                    depth: None,
                    fields: Some(words.fields),
                    spans: Some(words.spans),
                    sources: Some(words.sources),
                }),
                places,
            });
        }
    }

    pub(crate) fn finish(mut self, first: Option<&str>) -> Vec<Step> {
        if let Some(first) = first {
            self.steps.sort_by_key(|step| id(step) != first);
        }
        self.steps
    }
}

fn some<T>(held: T, empty: impl Fn(&T) -> bool) -> Option<T> {
    Some(held).filter(|held| !empty(held))
}

fn id(step: &Step) -> &str {
    match step {
        Step::Make(page) => page.id.as_deref().unwrap_or_default(),
        Step::Edit(edit) => &edit.page,
        Step::Delete(id) => id,
    }
}

fn starts(text: &str, title: &str) -> Option<(usize, usize)> {
    let wanted: Vec<String> = title.chars().map(|c| c.to_lowercase().collect()).collect();
    let held: Vec<(usize, char)> = text.char_indices().collect();
    let part_of_a_word = |at: Option<&(usize, char)>| at.is_some_and(|(_, c)| c.is_alphanumeric());
    held.windows(wanted.len().max(1))
        .enumerate()
        .find_map(|(from, window)| {
            let same = window
                .iter()
                .map(|(_, c)| c.to_lowercase().collect::<String>())
                .eq(wanted.iter().cloned());
            let next = held.get(from + window.len());
            let before = from.checked_sub(1).and_then(|before| held.get(before));
            let whole = same && !part_of_a_word(before) && !part_of_a_word(next);
            let end = next.map_or(text.len(), |(at, _)| *at);
            window.first().filter(|_| whole).map(|(start, _)| (*start, end))
        })
}

fn named(text: &str, name: &str) -> Option<(usize, usize)> {
    starts(text, name).filter(|(start, end)| text.get(*start..*end) == Some(name))
}

pub(crate) fn linked<'a>(text: &str, targets: &[&'a Target]) -> (Vec<NoteSpan>, Vec<&'a Target>) {
    let (mut found, mut left): (Vec<(usize, usize, &Target)>, Vec<&Target>) = (Vec::new(), Vec::new());
    for target in targets.iter().copied() {
        let title = starts(text, &target.title).filter(|_| !target.title.is_empty());
        let at = title.or_else(|| target.called.iter().find_map(|name| named(text, name)));
        match at.filter(|(start, end)| found.iter().all(|(from, to, _)| end <= from || start >= to)) {
            Some((start, end)) => found.push((start, end, target)),
            None => left.push(target),
        }
    }
    found.sort_by_key(|(start, ..)| *start);
    let units = |byte: usize| {
        let before = text.get(..byte).map_or(0, utf16::utf16_len);
        i64::try_from(before).unwrap_or(i64::MAX)
    };
    let (mut spans, mut last) = (Vec::new(), 0);
    for (start, end, target) in found {
        if start > last {
            spans.push(NoteSpan {
                end: units(start),
                marks: None,
            });
        }
        let href = json!(format!("{PAGE_LINK}{}", target.page));
        spans.push(NoteSpan {
            end: units(end),
            marks: Some(BTreeMap::from([("href".to_owned(), href)])),
        });
        last = end;
    }
    (spans, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(page: &str, title: &str) -> Target {
        Target::new(page.to_owned(), title.to_owned())
    }

    #[test]
    fn a_page_is_linked_where_its_title_is_said_as_whole_words_and_kept_apart_otherwise() {
        let targets = [
            target("m", "Mara"),
            target("t", "The tide"),
            target("l", "lamp"),
            target("x", "Fear"),
        ];
        let text = "\u{1f30a} Marana saw the tide before Mara did, by lamplight.";
        let (spans, left) = linked(text, &targets.iter().collect::<Vec<_>>());
        let ends: Vec<(i64, bool)> = spans.iter().map(|span| (span.end, span.marks.is_some())).collect();
        assert_eq!(ends, [(14, false), (22, true), (30, false), (34, true)]);
        let left: Vec<&str> = left.iter().map(|target| target.page.as_str()).collect();
        assert_eq!(left, ["l", "x"]);
    }
}

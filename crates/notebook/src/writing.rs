use std::collections::BTreeMap;

use serde_json::Value;
use wordperch_contract::types::{
    NoteBlockInput, NoteChangeBlock, NoteInsertBlock, NoteMoveBlock, NoteOperation, NoteRemoveBlock, NoteSetTitle,
    NoteSource,
};
use wordperch_core::utf16;
use wordperch_notebook_api::{
    Beside, Draft, Edits, Line, LineKind, NewPage, Operation, PageEdit, Place, Ports, Reading, Step, Tweak, Wish,
    Writing,
};
use wordperch_store::{Connection, Error, Result, Sqlite, uuid};

use crate::check;
use crate::model::{Block, blocks, kept_page, linked as span_link, live_page};
use crate::tidy::ahead::Ahead;
use crate::tidy::draft::{Target, Words, linked};
use crate::tidy::quotes::{self, Found, plain};

const AHEAD: Error = Error::Failure("notebook_past_place");
const QUOTE: Error = Error::Failure("notebook_quote_not_found");
const LONG: Error = Error::Failure("notebook_line_long");
const FIXED: Error = Error::Failure("notebook_line_fixed");
const NO_LINE: Error = Error::Failure("notebook_line_not_found");
const NO_WORDS: Error = Error::Failure("notebook_line_empty");
const NOT_OPENED: Error = Error::Failure("notebook_place_required");
const LONGEST: usize = 1_200;
const MOST_LINES: usize = 40;
const QUOTED_WORDS: usize = 4;
const FIXED_KINDS: [&str; 5] = ["link", "character", "picture", "table", "divider"];

struct Read {
    book: String,
    place: Place,
    reading: Reading,
    ahead: Ahead,
}

struct Guard {
    books: Vec<Read>,
    known: Vec<String>,
}

const fn wire(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Text => "paragraph",
        LineKind::Heading => "heading",
        LineKind::List => "list",
        LineKind::Numbered => "ordered",
        LineKind::Todo => "checklist",
        LineKind::Callout => "callout",
        LineKind::Question => "prompt",
        LineKind::Quote => "passage",
        LineKind::Picture => "picture",
    }
}

fn quoted(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for (open, close) in [('\u{201c}', '\u{201d}'), ('"', '"'), ('\u{ab}', '\u{bb}')] {
        let mut left = text;
        while let Some((_, after)) = left.split_once(open)
            && let Some((inside, rest)) = after.split_once(close)
        {
            if inside.split_whitespace().count() >= QUOTED_WORDS {
                found.push(inside);
            }
            left = rest;
        }
    }
    found
}

impl Guard {
    fn new<P: Ports<Sqlite>>(db: &Connection, reader: &str, writing: &Writing, own: Option<&str>) -> Result<Self> {
        let mut works: Vec<String> = Vec::new();
        for book in own.into_iter().chain(writing.books.iter().map(String::as_str)) {
            let work = P::work(db, book)?;
            if !works.contains(&work) {
                works.push(work);
            }
        }
        let names: Vec<&str> = works.iter().map(String::as_str).collect();
        check::open_to_agents::<P>(db, reader, &names)?;
        let mut known = writing.heard.clone();
        if let Wish::Change { page, .. } = &writing.wish {
            let shown = crate::fence::readable::<P>(db, reader, page)?;
            known.push(shown.page.title);
            known.extend(shown.blocks.into_iter().map(|block| block.text));
        }
        let mut books = Vec::new();
        for (at, book) in works.into_iter().enumerate() {
            let place = P::here(db, reader, &book)?;
            if place.is_none() && at == 0 && own.is_some() {
                return Err(NOT_OPENED);
            }
            let Some(place) = place else {
                continue;
            };
            let reading = P::reading(db, reader, &book, &[])?;
            let read = reading.read.iter().map(|passage| passage.text.as_str());
            let ahead = Ahead::new(&reading.unread, read.chain(known.iter().map(String::as_str)));
            books.push(Read {
                book,
                place,
                reading,
                ahead,
            });
        }
        Ok(Self { books, known })
    }

    fn places(&self) -> Vec<Place> {
        self.books.iter().map(|read| read.place.clone()).collect()
    }

    fn found(&self, quote: &str) -> Option<(&Read, Found)> {
        self.books
            .iter()
            .find_map(|read| Some((read, quotes::find(&read.reading.read, quote)?)))
    }

    fn said(&self, text: &str) -> Result<String> {
        let text = text.trim();
        if text.is_empty() {
            return Err(NO_WORDS);
        }
        if utf16::utf16_len(text) > LONGEST {
            return Err(LONG);
        }
        if self.books.iter().any(|read| read.ahead.told(text)) {
            return Err(AHEAD);
        }
        let known = |quote: &str| {
            let wanted = plain(quote);
            self.known.iter().any(|text| plain(text).contains(&wanted))
        };
        let invented = |quote: &&str| self.found(quote).is_none() && !known(quote);
        if quoted(text).iter().any(invented) {
            return Err(QUOTE);
        }
        Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    fn quote(&self, text: &str) -> Result<Words> {
        let (read, found) = self.found(text).ok_or(QUOTE)?;
        let source = cited(read, &found);
        let mut words = Words::new("passage", found.text);
        words.sources = vec![source];
        Ok(words)
    }

    fn picture(&self, line: &Line) -> Result<Words> {
        let Some(Value::Object(drawn)) = &line.picture else {
            return Err(Error::Failure("notebook_no_such_picture"));
        };
        let plain = drawn.get("plain").and_then(Value::as_str).unwrap_or_default();
        let text = if utf16::is_blank(&line.text) { plain } else { &line.text };
        let mut words = Words::new("picture", self.said(text)?);
        words.fields = drawn.clone().into_iter().collect::<BTreeMap<_, _>>();
        let quote = drawn.get("quote").and_then(Value::as_str);
        words.sources = match (quote.and_then(|quote| self.found(quote)), self.books.as_slice()) {
            (Some((read, found)), _) => vec![cited(read, &found)],
            (None, [read]) => vec![NoteSource {
                kind: "passage".to_owned(),
                id: None,
                thread: None,
                book: Some(read.book.clone()),
                edition: None,
                href: None,
                start: None,
                end: None,
                chapter: drawn.get("chapter").and_then(Value::as_i64),
            }],
            (None, _) => Vec::new(),
        };
        Ok(words)
    }
}

fn cited(read: &Read, found: &Found) -> NoteSource {
    NoteSource {
        kind: "passage".to_owned(),
        id: None,
        thread: None,
        book: Some(read.book.clone()),
        edition: Some(read.place.edition.clone()),
        href: Some(found.href.clone()),
        start: Some(found.start),
        end: Some(found.end),
        chapter: found.chapter,
    }
}

fn target(db: &Connection, reader: &str, page: &str) -> Result<Target> {
    let page = live_page(db, reader, page)?;
    Ok(Target::new(page.id, page.title))
}

fn insert(words: Words, places: &[Place], beside: &Beside) -> Result<(String, Operation)> {
    let id = uuid()?;
    let (after, before) = match beside {
        Beside::After(block) => (Some(block.clone()), None),
        Beside::Before(block) => (None, Some(block.clone())),
        Beside::Start | Beside::End => (None, None),
    };
    let operation = NoteOperation::Insert(NoteInsertBlock {
        r#type: "insert".to_owned(),
        block: input(&id, words),
        after,
        before,
    });
    let places = places.to_vec();
    Ok((id, Operation { operation, places }))
}

fn input(id: &str, words: Words) -> NoteBlockInput {
    NoteBlockInput {
        id: Some(id.to_owned()),
        kind: words.kind.to_owned(),
        text: words.text,
        depth: None,
        fields: Some(words.fields).filter(|fields| !fields.is_empty()),
        spans: Some(words.spans).filter(|spans| !spans.is_empty()),
        sources: Some(words.sources).filter(|sources| !sources.is_empty()),
    }
}

struct Pen<'a> {
    db: &'a Connection,
    reader: &'a str,
    guard: Guard,
    page: Option<String>,
    held: Vec<Block>,
    first: Option<String>,
}

impl Pen<'_> {
    fn targets(&self, pages: &[String]) -> Result<Vec<Target>> {
        let mut found: Vec<Target> = Vec::new();
        for page in pages {
            let fresh = !found.iter().any(|known| known.page == *page);
            if fresh && self.page.as_deref() != Some(page.as_str()) {
                found.push(target(self.db, self.reader, page)?);
            }
        }
        Ok(found)
    }

    fn worded(&self, line: &Line) -> Result<Vec<Words>> {
        let targets = self.targets(&line.links)?;
        let wanted: Vec<&Target> = targets.iter().collect();
        let mut words = match line.kind {
            LineKind::Quote => self.guard.quote(&line.text)?,
            LineKind::Picture => self.guard.picture(line)?,
            LineKind::Text
            | LineKind::Heading
            | LineKind::List
            | LineKind::Numbered
            | LineKind::Todo
            | LineKind::Callout
            | LineKind::Question => Words::new(wire(line.kind), self.guard.said(&line.text)?),
        };
        let left = if matches!(line.kind, LineKind::Quote | LineKind::Picture) {
            wanted
        } else {
            let (spans, left) = linked(&words.text, &wanted);
            words.spans = spans;
            left
        };
        Ok(std::iter::once(words)
            .chain(left.into_iter().map(Words::link))
            .collect())
    }

    fn held(&self, block: &str) -> Result<&Block> {
        self.held.iter().find(|held| held.id == block).ok_or(NO_LINE)
    }

    fn beside(&self, beside: &Beside) -> Beside {
        match (beside, &self.first) {
            (Beside::Start, Some(first)) => Beside::Before(first.clone()),
            (Beside::Start, None) => Beside::End,
            (known, _) => known.clone(),
        }
    }

    fn tweak(&self, tweak: &Tweak) -> Result<Vec<Operation>> {
        let places = self.guard.places();
        match tweak {
            Tweak::Add { line, beside } => self.add(line, beside, &places),
            Tweak::Reword { block, text, kind } => self.reword(block, text, *kind).map(|one| vec![one]),
            Tweak::Move { block, beside } => {
                self.held(block)?;
                let beside = self.beside(beside);
                let last = self.held.last().filter(|_| beside == Beside::End);
                let beside = last.map_or(beside, |last| Beside::After(last.id.clone()));
                let (after, before) = match beside {
                    Beside::After(anchor) => (Some(anchor), None),
                    Beside::Before(anchor) => (None, Some(anchor)),
                    Beside::Start | Beside::End => (None, None),
                };
                if after.as_ref().or(before.as_ref()) == Some(block) {
                    return Ok(Vec::new());
                }
                Ok(vec![Operation {
                    operation: NoteOperation::Move(NoteMoveBlock {
                        r#type: "move".to_owned(),
                        block: block.clone(),
                        after,
                        before,
                    }),
                    places: Vec::new(),
                }])
            }
            Tweak::Remove { block } => {
                self.held(block)?;
                Ok(vec![Operation {
                    operation: NoteOperation::Remove(NoteRemoveBlock {
                        r#type: "remove".to_owned(),
                        block: block.clone(),
                    }),
                    places: Vec::new(),
                }])
            }
            Tweak::Title(title) => Ok(vec![Operation {
                operation: NoteOperation::Title(NoteSetTitle {
                    r#type: "title".to_owned(),
                    title: self.guard.said(title)?,
                }),
                places,
            }]),
            Tweak::Link { block, to } => self.link(block.as_deref(), to).map(|one| vec![one]),
        }
    }

    fn add(&self, line: &Line, beside: &Beside, places: &[Place]) -> Result<Vec<Operation>> {
        let mut beside = self.beside(beside);
        let mut all = Vec::new();
        for words in self.worded(line)? {
            let (id, operation) = insert(words, places, &beside)?;
            all.push(operation);
            if beside != Beside::End {
                beside = Beside::After(id);
            }
        }
        Ok(all)
    }

    fn reword(&self, block: &str, text: &str, kind: Option<LineKind>) -> Result<Operation> {
        let was = self.held(block)?;
        if FIXED_KINDS.contains(&was.content.kind.as_str()) || kind == Some(LineKind::Picture) {
            return Err(FIXED);
        }
        let quotes = kind.map_or(was.content.kind == "passage", |kind| kind == LineKind::Quote);
        let mut words = if quotes {
            self.guard.quote(text)?
        } else {
            Words::new("", self.guard.said(text)?)
        };
        if !quotes {
            let mut again = Vec::new();
            for page in was.content.spans.iter().filter_map(span_link) {
                let page = kept_page(self.db, self.reader, page)?;
                again.extend(
                    page.filter(|page| page.deleted_at.is_none())
                        .map(|page| Target::new(page.id, page.title)),
                );
            }
            words.spans = linked(&words.text, &again.iter().collect::<Vec<_>>()).0;
        }
        let fresh = quotes || was.content.kind == "passage";
        Ok(self.changed(block, kind, words, fresh))
    }

    fn changed(&self, block: &str, kind: Option<LineKind>, words: Words, sources: bool) -> Operation {
        Operation {
            operation: NoteOperation::Change(NoteChangeBlock {
                r#type: "change".to_owned(),
                block: block.to_owned(),
                kind: kind.map(|kind| wire(kind).to_owned()),
                text: Some(words.text),
                depth: None,
                fields: None,
                spans: Some(words.spans),
                sources: sources.then_some(words.sources),
            }),
            places: self.guard.places(),
        }
    }

    fn link(&self, block: Option<&str>, to: &str) -> Result<Operation> {
        let places = self.guard.places();
        let target = target(self.db, self.reader, to)?;
        if self.page.as_deref() == Some(target.page.as_str()) {
            return Err(Error::Failure("notebook_links_to_itself"));
        }
        let Some(block) = block else {
            return Ok(insert(Words::link(&target), &places, &Beside::End)?.1);
        };
        let held = self.held(block)?;
        let plain = held.content.spans.is_empty() && !FIXED_KINDS.contains(&held.content.kind.as_str());
        let (spans, left) = linked(&held.content.text, &[&target]);
        if !plain || held.content.kind == "passage" || !left.is_empty() {
            return Ok(insert(Words::link(&target), &places, &Beside::After(block.to_owned()))?.1);
        }
        let mut words = Words::new("", held.content.text.clone());
        words.spans = spans;
        Ok(self.changed(block, None, words, false))
    }
}

pub(crate) fn drafted<P: Ports<Sqlite>>(db: &Connection, reader: &str, writing: &Writing) -> Result<Edits> {
    let step = match &writing.wish {
        Wish::Make {
            title,
            kind,
            book,
            lines,
        } => {
            if lines.len() > MOST_LINES {
                return Err(Error::Failure("notebook_too_many_operations"));
            }
            let pen = Pen {
                db,
                reader,
                guard: Guard::new::<P>(db, reader, writing, book.as_deref())?,
                page: None,
                held: Vec::new(),
                first: None,
            };
            let places = pen.guard.places();
            let mut drafts = Vec::new();
            for line in lines {
                for words in pen.worded(line)? {
                    drafts.push(Draft {
                        block: input(&uuid()?, words),
                        places: places.clone(),
                    });
                }
            }
            Step::Make(NewPage {
                id: None,
                title: pen.guard.said(title)?,
                kind: kind.clone(),
                book: book.clone(),
                layout: None,
                blocks: drafts,
                places,
            })
        }
        Wish::Change { page, revision, tweaks } => {
            if tweaks.len() > MOST_LINES {
                return Err(Error::Failure("notebook_too_many_operations"));
            }
            let own = live_page(db, reader, page)?;
            let held = blocks(db, page)?;
            let pen = Pen {
                db,
                reader,
                guard: Guard::new::<P>(db, reader, writing, own.book.as_deref())?,
                page: Some(page.clone()),
                first: held.first().map(|block| block.id.clone()),
                held,
            };
            let mut operations = Vec::new();
            for tweak in tweaks {
                operations.extend(pen.tweak(tweak)?);
            }
            if operations.is_empty() {
                return Err(Error::Failure("notebook_nothing_to_change"));
            }
            Step::Edit(PageEdit {
                page: page.clone(),
                revision: *revision,
                operations,
            })
        }
    };
    Ok(Edits {
        operation: writing.operation.clone(),
        origin: writing.origin,
        summary: None,
        notice: None,
        steps: vec![step],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_longer_words_in_quotation_marks_claim_to_be_the_books() {
        let text = "She said \u{201c}the lamp was never lit again\u{201d}, not \"the lamp\".";
        assert_eq!(quoted(text), ["the lamp was never lit again"]);
        assert_eq!(quoted("It\u{2019}s \u{201c}unclosed for ever and ever"), [""; 0]);
    }
}

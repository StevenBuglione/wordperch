use std::collections::BTreeMap;

use serde_json::Value;
use wordperch_contract::types::{NoteAuthor, NoteBlockInput, NotePageChangeOrigin, NoteSource, NoteSpan};
use wordperch_core::utf16;
use wordperch_notebook_api::{Edits, Place, Ports, Step};
use wordperch_store::{Connection, Error, Result, Sqlite};

use crate::model::{Content, written};

pub(crate) const PAGES: i64 = 10_000;
pub(crate) const BLOCKS: usize = 2_000;
pub(crate) const PAGE_UNITS: usize = 2_000_000;
const OPERATIONS: usize = 200;
const FIRST_BLOCKS: usize = 500;
const STEPS: usize = 100;
const TEXT: usize = 20_000;
const TITLE: usize = 200;
const SAYING: usize = 500;
const FIELDS: usize = 65_536;
const DEEPEST: i64 = 8;
const SOURCES: usize = 20;
const PLACES: usize = 8;
const WHOLE: &str = "book";
const KINDS: [&str; 6] = ["page", "idea", "person", "question", "story", WHOLE];
const SHOWN: [&str; 13] = [
    "paragraph",
    "heading",
    "list",
    "ordered",
    "checklist",
    "callout",
    "divider",
    "passage",
    "link",
    "character",
    "table",
    "research",
    "prompt",
];

pub(crate) const INVALID: Error = Error::Failure("invalid_notebook");
const INVALID_BLOCK: Error = Error::Failure("invalid_notebook_block");

fn id(text: &str, least: usize) -> bool {
    (least..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn name(text: &str, joint: u8) -> bool {
    (1..=32).contains(&text.len())
        && text.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == joint)
}

pub(crate) const fn by_agent(origin: NotePageChangeOrigin) -> bool {
    !matches!(origin, NotePageChangeOrigin::Reader)
}

pub(crate) const fn author(origin: NotePageChangeOrigin) -> NoteAuthor {
    if by_agent(origin) {
        NoteAuthor::Agent
    } else {
        NoteAuthor::Reader
    }
}

pub(crate) fn title(text: &str) -> Result<String> {
    let title = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if utf16::utf16_len(&title) > TITLE {
        return Err(INVALID);
    }
    Ok(title)
}

pub(crate) fn layout(text: &str) -> Result<String> {
    if name(text, b'-') {
        Ok(text.to_owned())
    } else {
        Err(INVALID)
    }
}

pub(crate) fn kind(text: Option<&str>) -> Result<String> {
    let kind = text.unwrap_or("page");
    if KINDS.contains(&kind) {
        Ok(kind.to_owned())
    } else {
        Err(INVALID)
    }
}

pub(crate) fn recasts(kind: &str) -> bool {
    kind != WHOLE
}

pub(crate) fn recast(was: &str, kind: &str) -> Result<String> {
    if !recasts(was) || !recasts(kind) {
        return Err(INVALID);
    }
    self::kind(Some(kind))
}

pub(crate) fn page_id(given: Option<&str>) -> Result<String> {
    match given {
        None => wordperch_store::uuid(),
        Some(given) if id(given, 8) => Ok(given.to_owned()),
        Some(_) => Err(INVALID),
    }
}

pub(crate) fn block_id(given: Option<&str>) -> Result<String> {
    match given {
        None => wordperch_store::uuid(),
        Some(given) if id(given, 1) => Ok(given.to_owned()),
        Some(_) => Err(INVALID_BLOCK),
    }
}

pub(crate) fn edits(edits: &Edits) -> Result<()> {
    let long = |text: &Option<String>| text.as_deref().is_some_and(|text| utf16::utf16_len(text) > SAYING);
    if !id(&edits.operation, 8) || edits.steps.is_empty() || long(&edits.summary) || long(&edits.notice) {
        return Err(INVALID);
    }
    let many = |count: usize| count > OPERATIONS;
    let too_many = edits.steps.len() > STEPS
        || edits.steps.iter().any(|step| match step {
            Step::Make(page) => page.blocks.len() > FIRST_BLOCKS,
            Step::Edit(edit) => many(edit.operations.len()),
            Step::Delete(_) => false,
        });
    if too_many {
        return Err(Error::Failure("notebook_too_many_operations"));
    }
    let empty = edits
        .steps
        .iter()
        .any(|step| matches!(step, Step::Edit(edit) if edit.operations.is_empty() || edit.revision < 1));
    if empty { Err(INVALID) } else { Ok(()) }
}

pub(crate) fn drafted(block: &NoteBlockInput, author: NoteAuthor) -> Result<Content> {
    settled(Content {
        kind: block.kind.clone(),
        text: block.text.clone(),
        depth: block.depth.unwrap_or(0),
        fields: fields(block.fields.as_ref()),
        spans: block.spans.clone().unwrap_or_default(),
        sources: block.sources.clone().unwrap_or_default(),
        author,
        places: Vec::new(),
    })
}

pub(crate) fn fields(given: Option<&BTreeMap<String, Value>>) -> BTreeMap<String, Value> {
    given
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

fn cells(fields: &BTreeMap<String, Value>) -> Option<String> {
    let rows = fields.get("cells")?.as_array()?;
    let row = |row: &Value| {
        let cells = row.as_array().into_iter().flatten().filter_map(Value::as_str);
        cells.collect::<Vec<_>>().join(" | ")
    };
    Some(rows.iter().map(row).collect::<Vec<_>>().join("\n"))
}

pub(crate) fn settled(mut content: Content) -> Result<Content> {
    if content.kind == "table"
        && let Some(words) = cells(&content.fields)
    {
        content.text = utf16::take(&words, TEXT).into_owned();
        content.spans.clear();
    }
    let length = utf16::utf16_len(&content.text);
    let wordless = !SHOWN.contains(&content.kind.as_str()) && utf16::is_blank(&content.text);
    if !name(&content.kind, b'_')
        || length > TEXT
        || !(0..=DEEPEST).contains(&content.depth)
        || wordless
        || !spanned(&content.spans, length)
        || !sourced(&content.sources)
        || written(&content.fields)?.len() + written(&content.spans)?.len() > FIELDS
    {
        return Err(INVALID_BLOCK);
    }
    Ok(content)
}

fn spanned(spans: &[NoteSpan], length: usize) -> bool {
    let mut last = 0;
    spans.iter().all(|span| {
        let fits = span.end > last && usize::try_from(span.end).is_ok_and(|end| end <= length);
        last = span.end;
        fits
    })
}

fn sourced(sources: &[NoteSource]) -> bool {
    let short = |text: &Option<String>, most: usize| text.as_deref().is_none_or(|t| (1..=most).contains(&t.len()));
    let counted = |number: Option<i64>| number.is_none_or(|n| (0..=i64::from(i32::MAX)).contains(&n));
    sources.len() <= SOURCES
        && sources.iter().all(|source| {
            let named = match source.kind.as_str() {
                "note" | "message" => source.id.is_some(),
                "passage" => source.id.is_none(),
                _ => false,
            };
            named
                && [&source.id, &source.thread, &source.book, &source.edition]
                    .iter()
                    .all(|text| short(text, 64))
                && short(&source.href, 2_048)
                && [source.start, source.end, source.chapter].into_iter().all(counted)
        })
}

pub(crate) fn placed(kept: &mut Vec<Place>, more: &[Place], needed: bool) -> Result<()> {
    if needed && more.is_empty() {
        return Err(Error::Failure("notebook_place_required"));
    }
    for place in more {
        match kept
            .iter_mut()
            .find(|known| known.book == place.book && known.edition == place.edition)
        {
            Some(known) if known.spot() < place.spot() => place.clone_into(known),
            Some(_) => {}
            None => kept.push(place.clone()),
        }
    }
    if kept.len() > PLACES {
        Err(INVALID_BLOCK)
    } else {
        Ok(())
    }
}

pub(crate) fn open_to_agents<P: Ports<Sqlite>>(db: &Connection, reader: &str, books: &[&str]) -> Result<()> {
    for book in books {
        if P::private(db, reader, book)? {
            return Err(Error::Failure("intelligence_book_private"));
        }
    }
    Ok(())
}

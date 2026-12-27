use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use wordperch_contract::types::{NoteAuthor, NoteBlock, NotePage, NoteScrap};
use wordperch_core::utf16;
use wordperch_notebook_api::{
    Excerpt, KnownBlock, KnownPage, OpenQuestion, Packet, Passage, Place, Ports, Reading, StorySoFar,
};
use wordperch_store::{Connection, Result, Sqlite};

use super::{ANSWERS, FROM, WORDPERCH};
use crate::model::{self, clip, linked, written};
use crate::read::{self, Only};
use crate::{fence, journal, pairs, quiet, record, way};

const DAY: i64 = 24 * 60 * 60 * 1_000;
const RECENT: i64 = 21 * DAY;
const KEPT: i64 = 30 * DAY;
const BETWEEN_QUESTIONS: i64 = 3 * DAY;
const SCRAPS: usize = 40;
const PAGES: usize = 60;
const BLOCKS: usize = 8;
const BODIES: usize = 6_000;
const LINE: usize = 240;
const QUESTIONS: usize = 6;
const LOOKED_UP: usize = 4;
const AROUND_SCRAPS: usize = 7;
const EXCERPTS: usize = 16;
const EXCERPT: usize = 700;
const EXCERPT_BYTES: usize = 20_000;

pub(crate) fn new_scraps<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    now: i64,
) -> Result<Vec<NoteScrap>> {
    let mut scraps = journal::scraps::<P>(db, reader, book)?;
    let considered = record::considered(db, reader, now - KEPT)?;
    scraps.retain(|scrap| scrap.created_at > now - RECENT && !considered.contains(&scrap.id));
    scraps.reverse();
    Ok(scraps)
}

pub(crate) fn operation(parts: &[&str], mut ids: Vec<&str>) -> String {
    ids.sort_unstable();
    let mut hash = Sha256::new();
    for part in parts.iter().copied().chain(ids) {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    let mut text = String::with_capacity(36);
    for (at, byte) in hash.finalize().iter().take(16).enumerate() {
        if [4, 6, 8, 10].contains(&at) {
            text.push('-');
        }
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub(crate) fn packet<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, now: i64) -> Result<Option<Packet>> {
    let work = P::work(db, book)?;
    let mut scraps = new_scraps::<P>(db, reader, &work, now)?;
    scraps.truncate(SCRAPS);
    let place = P::here(db, reader, &work)?;
    let Some(place) = place.filter(|_| !scraps.is_empty()) else {
        return Ok(None);
    };
    let books = read::same_books::<P>(db, reader, &work)?;
    let mut held = pages::<P>(db, reader, &books)?;
    held.retain(|held| held.page.kind != "book");
    let (story, told) = story(db, &place, &mut held)?;
    let (questions, waiting) = questions(&held);
    let asked: Vec<&str> = questions
        .iter()
        .map(|question| question.block.text.as_str())
        .chain(
            scraps
                .iter()
                .filter(|scrap| scrap.kind == "question")
                .map(|scrap| scrap.text.as_str()),
        )
        .take(LOOKED_UP)
        .collect();
    let reading = P::reading(db, reader, &work, &asked)?;
    let fresh = untold::<P>(db, told.as_ref(), &reading)?;
    let rules = way::here::<P>(db, reader, &work)?;
    let may_ask = !waiting && !record::asked_since(db, reader, now - BETWEEN_QUESTIONS)?;
    let excerpts = excerpts(&reading, &scraps, &fresh);
    let wonder = quiet::wonder(db, reader, &work, &reading, &excerpts)?;
    let elsewhere = pairs::related::<P>(db, reader, &books, &scraps)?;
    Ok(Some(Packet {
        operation: operation(&[reader, &work], scraps.iter().map(|scrap| scrap.id.as_str()).collect()),
        title: P::title(db, &work)?,
        about: record::taken_for(db, reader, &written(&books)?)?,
        pages: relevant(held, &scraps),
        excerpts,
        book: work,
        place,
        scraps,
        story,
        questions,
        reading,
        rules,
        layout: way::layout(db, reader)?,
        may_ask,
        wonder,
        elsewhere,
    }))
}

pub(crate) struct Held {
    pub(crate) page: KnownPage,
    pub(crate) chapter: Option<i64>,
}

pub(crate) fn pages<P: Ports<Sqlite>>(db: &Connection, reader: &str, books: &[String]) -> Result<Vec<Held>> {
    let only = Only {
        books: Some(books),
        ..Only::default()
    };
    let mut held = Vec::new();
    for card in read::listed(db, reader, &only, PAGES)?.pages {
        held.push(known(fence::readable::<P>(db, reader, &card.id)?));
    }
    Ok(held)
}

pub(crate) fn known(page: NotePage) -> Held {
    Held {
        chapter: page.page.chapter,
        page: KnownPage {
            id: page.page.id,
            title: page.page.title,
            kind: page.page.kind,
            revision: page.page.revision,
            blocks: page.blocks.into_iter().map(block).collect(),
            links: page.links.into_iter().map(|link| link.page).collect(),
        },
    }
}

fn block(block: NoteBlock) -> KnownBlock {
    let spans = block.spans.unwrap_or_default();
    KnownBlock {
        by_reader: block.author == NoteAuthor::Reader,
        links: spans.iter().filter_map(linked).map(str::to_owned).collect(),
        id: block.id,
        kind: block.kind,
        text: block.text,
        fields: block.fields.unwrap_or_default(),
        sources: block.sources.unwrap_or_default(),
    }
}

fn story(db: &Connection, place: &Place, held: &mut Vec<Held>) -> Result<(StorySoFar, Option<Place>)> {
    let Some(at) = held.iter().position(|held| held.page.kind == "story") else {
        return Ok((StorySoFar::Untold, None));
    };
    let page = held.remove(at).page;
    let whole = model::blocks(db, &page.id)?;
    if page.title.is_empty() || whole.len() != page.blocks.len() {
        return Ok((StorySoFar::OutOfReach, None));
    }
    let told = whole
        .iter()
        .flat_map(|block| &block.content.places)
        .filter(|told| told.book == place.book && told.edition == place.edition)
        .max_by_key(|told| told.spot())
        .cloned();
    let ours = page
        .blocks
        .last()
        .filter(|block| !block.by_reader && block.kind == "paragraph");
    let story = match ours.cloned() {
        Some(block) => StorySoFar::Ours { page, block },
        None => StorySoFar::Theirs { page },
    };
    Ok((story, told))
}

fn unanswered(block: &KnownBlock) -> bool {
    let answer = block.fields.get("answer").and_then(Value::as_str);
    block.kind == "prompt" && answer.is_none_or(utf16::is_blank)
}

fn field<'a>(block: &'a KnownBlock, name: &str) -> Option<&'a str> {
    block.fields.get(name).and_then(Value::as_str)
}

fn questions(held: &[Held]) -> (Vec<OpenQuestion>, bool) {
    let (mut open, mut waiting) = (Vec::new(), false);
    for Held { page, chapter } in held {
        let answered: HashSet<&str> = page.blocks.iter().filter_map(|block| field(block, ANSWERS)).collect();
        for block in page.blocks.iter().filter(|block| unanswered(block)) {
            if field(block, FROM) == Some(WORDPERCH) {
                waiting = true;
            } else if !answered.contains(block.id.as_str()) && !utf16::is_blank(&block.text) {
                let sources = block.sources.iter().filter_map(|source| source.chapter);
                open.push(OpenQuestion {
                    page: page.id.clone(),
                    revision: page.revision,
                    chapter: sources.min().or(*chapter),
                    block: block.clone(),
                });
            }
        }
    }
    open.truncate(QUESTIONS);
    (open, waiting)
}

fn long_words(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 3)
        .map(str::to_lowercase)
}

fn shared(words: &HashSet<String>, text: &str) -> usize {
    long_words(text).filter(|word| words.contains(word)).count()
}

fn relevant(held: Vec<Held>, scraps: &[NoteScrap]) -> Vec<KnownPage> {
    let words: HashSet<String> = scraps
        .iter()
        .flat_map(|scrap| long_words(&scrap.quote).chain(long_words(&scrap.text)))
        .collect();
    let named = held
        .into_iter()
        .map(|held| held.page)
        .filter(|page| !page.title.is_empty());
    let mut ranked: Vec<(usize, KnownPage)> = named
        .map(|mut page| {
            let body: usize = page.blocks.iter().map(|block| shared(&words, &block.text)).sum();
            page.blocks.retain(|block| !utf16::is_blank(&block.text));
            let old = page.blocks.len().saturating_sub(BLOCKS);
            page.blocks.drain(..old);
            (shared(&words, &page.title) * 3 + body, page)
        })
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let mut room = BODIES;
    let pages = ranked.into_iter().map(|(_, mut page)| {
        let size: usize = page
            .blocks
            .iter()
            .map(|block| utf16::utf16_len(&block.text).min(LINE))
            .sum();
        if size > room {
            page.blocks.clear();
        } else {
            room -= size;
        }
        page
    });
    pages.collect()
}

fn untold<P: Ports<Sqlite>>(db: &Connection, told: Option<&Place>, reading: &Reading) -> Result<Vec<usize>> {
    let Some(told) = told else {
        return Ok((0..reading.read.len()).collect());
    };
    let end = |passage: &Passage| (passage.href.clone(), i32::try_from(passage.end).unwrap_or(i32::MAX));
    let ends: Vec<(String, i32)> = reading.read.iter().map(end).collect();
    let passed = P::passed(db, told, &ends)?.into_iter().enumerate();
    Ok(passed.filter(|(_, passed)| !passed).map(|(at, _)| at).collect())
}

fn spread(from: &[usize], most: usize) -> impl Iterator<Item = usize> {
    let (count, most) = (from.len(), most.min(from.len()));
    (0..most).filter_map(move |at| from.get((at * 2 + 1) * count / (most * 2)).copied())
}

pub(crate) fn spread_passages(reading: &Reading, scraps: &[NoteScrap]) -> Vec<Excerpt> {
    let whole: Vec<usize> = (0..reading.read.len()).collect();
    excerpts(reading, scraps, &whole)
}

fn excerpts(reading: &Reading, scraps: &[NoteScrap], fresh: &[usize]) -> Vec<Excerpt> {
    let mut chosen: BTreeMap<usize, i64> = BTreeMap::new();
    for scrap in scraps.iter().filter(|scrap| scrap.kind != "question") {
        let (Some(href), Some(start)) = (&scrap.href, scrap.start) else {
            continue;
        };
        let holds = |passage: &Passage| passage.href == *href && (passage.start..=passage.end).contains(&start);
        if let Some(at) = reading.read.iter().position(holds)
            && chosen.len() < AROUND_SCRAPS
        {
            chosen.entry(at).or_insert(start);
        }
    }
    let answers = reading.found.iter().flat_map(|found| found.iter().rev().take(2));
    for at in answers.copied().chain(spread(fresh, EXCERPTS)) {
        if chosen.len() < EXCERPTS
            && let Some(passage) = reading.read.get(at)
        {
            chosen.entry(at).or_insert(passage.start);
        }
    }
    let (mut out, mut bytes) = (Vec::new(), 0);
    for (at, start) in chosen {
        let Some(passage) = reading.read.get(at) else {
            continue;
        };
        let text = around(passage, start);
        bytes += text.len();
        if bytes > EXCERPT_BYTES {
            break;
        }
        if !text.is_empty() {
            out.push(Excerpt {
                chapter: passage.chapter,
                text,
            });
        }
    }
    out
}

fn around(passage: &Passage, at: i64) -> String {
    let into = usize::try_from(at - passage.start).unwrap_or(0);
    let from = if into < EXCERPT / 2 { 0 } else { into - EXCERPT / 3 };
    let rest: String = if from == 0 {
        passage.text.clone()
    } else {
        let mut units = 0;
        let rest = passage.text.chars().skip_while(|c| {
            let before = units < from;
            units += c.len_utf16();
            before
        });
        rest.skip_while(|c| !c.is_whitespace()).collect()
    };
    clip(&rest, EXCERPT)
}

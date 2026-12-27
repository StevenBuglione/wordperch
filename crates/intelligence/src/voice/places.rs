use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::reading::reach::place_ahead;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::scope::Passage as Read;
use wordperch_intelligence_api::voice::Place;
use wordperch_library_api::catalog::states::CHAPTER_MIN_CHARS;
use wordperch_library_api::notes::Notes as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;
use wordperch_reading_api::printed::{Begins, Printed as _};
use wordperch_store::Result;

use super::commands::{Chapter, heading_number};

const HEADING: usize = 80;
const QUOTE: i32 = 4_000;
const EXCERPT: i32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    First,
    Last,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    Found(Place),
    Edge(Edge),
    OnlyNamed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Passage {
    pub(super) start: i32,
    pub(super) end: i32,
    pub(super) quote: String,
}

pub(super) fn reached<C: crate::Config>(
    db: &Connection,
    edition: &str,
    place: &Place,
    passages: &[Read],
) -> Result<Option<usize>> {
    let hrefs = C::Position::section_hrefs(db, edition)?;
    let section = |href: &str| hrefs.iter().position(|known| known == href);
    let here = section(&place.href);
    Ok(passages.iter().rposition(|read| {
        if read.href == place.href {
            read.start <= place.offset
        } else {
            section(&read.href) < here
        }
    }))
}

type Blocks = Vec<(i32, i32)>;

pub(super) fn sections(db: &Connection, edition: &str) -> Result<Vec<String>> {
    let hrefs = db
        .prepare_cached("SELECT href FROM reading_resource WHERE edition_id=? AND TRIM(text)<>'' ORDER BY rowid")?
        .query_map([edition], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(hrefs)
}

fn section_text(db: &Connection, edition: &str, href: &str) -> Result<Option<String>> {
    let text = db
        .query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| r.get(0),
        )
        .optional()?;
    Ok(text)
}

fn length(text: &str) -> i32 {
    i32::try_from(utf16::utf16_len(text)).unwrap_or(i32::MAX)
}

fn blocks(db: &Connection, edition: &str, href: &str) -> Result<Blocks> {
    let blocks: Blocks = db
        .prepare_cached(
            "SELECT start_utf16, end_utf16 FROM reading_block WHERE edition_id=? AND href=? AND end_utf16>start_utf16 ORDER BY start_utf16",
        )?
        .query_map([edition, href], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if blocks.is_empty() {
        let whole = section_text(db, edition, href)?.map(|text| (0, length(&text)));
        return Ok(whole.into_iter().filter(|(_, end)| *end > 0).collect());
    }
    Ok(blocks)
}

pub(super) fn exists(db: &Connection, edition: &str, place: &Place) -> Result<bool> {
    let text = section_text(db, edition, &place.href)?;
    Ok(text.is_some_and(|text| (0..=length(&text)).contains(&place.offset)))
}

fn block_at(blocks: &Blocks, offset: i32) -> usize {
    blocks
        .iter()
        .rposition(|(start, _)| *start <= offset)
        .unwrap_or_default()
}

pub(super) fn step(
    db: &Connection,
    edition: &str,
    from: &Place,
    passages: u32,
    forward: bool,
) -> Result<(Target, Option<Edge>)> {
    let sections = sections(db, edition)?;
    let Some(mut section) = sections.iter().position(|href| *href == from.href) else {
        return Ok((Target::Unknown, None));
    };
    let mut here = blocks(db, edition, &from.href)?;
    let mut at = block_at(&here, from.offset);
    let (mut left, mut edge) = (passages, None);
    let end = if forward { Edge::Last } else { Edge::First };
    while left > 0 {
        let within = if forward { at.checked_add(1) } else { at.checked_sub(1) };
        if let Some(next) = within.filter(|next| *next < here.len()) {
            at = next;
        } else {
            let beyond = if forward {
                section.checked_add(1)
            } else {
                section.checked_sub(1)
            };
            let Some((next, href)) = beyond.and_then(|next| Some((next, sections.get(next)?))) else {
                edge = Some(end);
                break;
            };
            section = next;
            here = blocks(db, edition, href)?;
            at = if forward { 0 } else { here.len().saturating_sub(1) };
        }
        left -= 1;
    }
    if let Some(edge) = edge.filter(|_| left == passages) {
        return Ok((Target::Edge(edge), Some(edge)));
    }
    let found = sections.get(section).zip(here.get(at));
    let target = found.map_or(Target::Unknown, |(href, (start, _))| {
        Target::Found(Place {
            href: href.clone(),
            offset: *start,
        })
    });
    Ok((target, edge))
}

pub(super) fn chapter<C: crate::Config>(
    db: &Connection,
    edition: &str,
    from: &Place,
    chapter: Chapter,
) -> Result<Target> {
    let sections = sections(db, edition)?;
    let start = |href: &String| {
        Target::Found(Place {
            href: href.clone(),
            offset: 0,
        })
    };
    let current = sections.iter().position(|href| *href == from.href);
    let beside = |next: Option<usize>, edge| {
        next.and_then(|next| sections.get(next))
            .map_or(Target::Edge(edge), start)
    };
    if let Chapter::Numbered(number) | Chapter::Listed(number) = chapter
        && let Some(found) = printed::<C>(db, edition, number)?
    {
        return Ok(found);
    }
    Ok(match (chapter, current) {
        (Chapter::Numbered(number), _) => match numbered(db, edition, &sections, number)? {
            Headed::At(href) => start(href),
            Headed::Elsewhere => Target::Unknown,
            Headed::Never if !C::Printed::chapters(db, edition)?.is_empty() => Target::OnlyNamed,
            Headed::Never => listed::<C>(db, edition, &sections, number)?.map_or(Target::Unknown, start),
        },
        (Chapter::Listed(number), _) => listed::<C>(db, edition, &sections, number)?.map_or(Target::Unknown, start),
        (_, None) => Target::Unknown,
        (Chapter::Next, Some(at)) => beside(at.checked_add(1), Edge::Last),
        (Chapter::Previous, Some(at)) => beside(at.checked_sub(1), Edge::First),
        (Chapter::Start, Some(at)) => beside(Some(at), Edge::First),
    })
}

fn printed<C: crate::Config>(db: &Connection, edition: &str, number: u32) -> Result<Option<Target>> {
    let begins = C::Printed::chapters(db, edition)?;
    if begins.iter().all(|one| one.number.is_none()) {
        return Ok(None);
    }
    let number = i32::try_from(number).ok();
    let found = begins.into_iter().find(|one| number.is_some() && one.number == number);
    let target = |one: Begins| {
        Target::Found(Place {
            href: one.href,
            offset: one.offset,
        })
    };
    Ok(Some(found.map_or(Target::Unknown, target)))
}

fn listed<'a, C: crate::Config>(
    db: &Connection,
    edition: &str,
    sections: &'a [String],
    number: u32,
) -> Result<Option<&'a String>> {
    let long: Vec<String> = db
        .prepare_cached("SELECT href FROM reading_resource WHERE edition_id=? AND LENGTH(text)>=?")?
        .query_map(params![edition, CHAPTER_MIN_CHARS], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let number = i32::try_from(number).ok();
    let mut first = None;
    for href in sections {
        if number.is_none() || C::Notes::chapter(db, edition, href)? != number {
            continue;
        }
        if long.contains(href) {
            return Ok(Some(href));
        }
        first = first.or(Some(href));
    }
    Ok(first)
}

enum Headed<'a> {
    At(&'a String),
    Elsewhere,
    Never,
}

fn numbered<'a>(db: &Connection, edition: &str, sections: &'a [String], number: u32) -> Result<Headed<'a>> {
    let openings: Vec<(String, String)> = db
        .prepare_cached("SELECT href, SUBSTR(text,1,400) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let named: Vec<(u32, &String)> = openings
        .iter()
        .filter_map(|(href, text)| {
            let heading = text.trim_start().lines().next().unwrap_or_default();
            let said = heading_number(&utf16::take(heading, HEADING))?;
            Some((said, sections.iter().find(|section| *section == href)?))
        })
        .collect();
    if named.is_empty() {
        return Ok(Headed::Never);
    }
    let mut matching = named.iter().filter(|(said, _)| *said == number);
    Ok(match (matching.next(), matching.next()) {
        (Some((_, href)), None) => Headed::At(href),
        _ => Headed::Elsewhere,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Called {
    Number(i32),
    Name(String),
    Later,
}

pub(super) fn called<C: crate::Config>(
    db: &Connection,
    reader: &str,
    edition: &str,
    place: &Place,
) -> Result<Option<Called>> {
    if let Some(number) = C::Printed::chapter_at(db, edition, &place.href, place.offset)? {
        return Ok(Some(Called::Number(number)));
    }
    if ahead::<C>(db, reader, edition, place)? {
        return Ok(Some(Called::Later));
    }
    let edition = edition.to_owned();
    let mut stretches = C::Printed::stretches(db, std::slice::from_ref(&edition))?;
    let mut within = stretches.remove(&edition).unwrap_or_default().into_iter();
    let here = within.rfind(|one| one.href == place.href && one.offset <= place.offset);
    Ok(here.and_then(|one| one.title).map(Called::Name))
}

pub(super) fn ahead<C: crate::Config>(db: &Connection, reader: &str, edition: &str, place: &Place) -> Result<bool> {
    let reach = C::Evidence::confirmed_reach(db, reader, edition)?;
    let hrefs = C::Position::section_hrefs(db, edition)?;
    Ok(place_ahead(&hrefs, Some((&place.href, place.offset)), &reach))
}

fn slice(text: &str, start: i32, end: i32) -> Option<Passage> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let from = usize::try_from(start).ok()?;
    let mut to = usize::try_from(end).ok()?.min(units.len());
    let halved = to < units.len()
        && units
            .get(to.checked_sub(1)?)
            .is_some_and(|unit| (0xd800..0xdc00).contains(unit));
    to -= usize::from(halved);
    let quote = utf16::from_units(units.get(from..to)?);
    let kept = quote.trim_end();
    let end = start.checked_add(length(kept))?;
    (!utf16::is_blank(kept)).then(|| Passage {
        start,
        end,
        quote: kept.to_owned(),
    })
}

pub(super) fn passage(db: &Connection, edition: &str, place: &Place, until: Option<i32>) -> Result<Option<Passage>> {
    let Some(text) = section_text(db, edition, &place.href)? else {
        return Ok(None);
    };
    if let Some(until) = until.filter(|until| *until > place.offset && *until - place.offset <= QUOTE) {
        return Ok(slice(&text, place.offset, until));
    }
    let blocks = blocks(db, edition, &place.href)?;
    let block = blocks.get(block_at(&blocks, place.offset));
    Ok(block.and_then(|(start, end)| slice(&text, *start, (*end).min(start.saturating_add(QUOTE)))))
}

pub(super) fn excerpt(db: &Connection, edition: &str, place: &Place) -> Result<Option<String>> {
    let Some(text) = section_text(db, edition, &place.href)? else {
        return Ok(None);
    };
    let cut = slice(&text, place.offset, place.offset.saturating_add(EXCERPT));
    Ok(cut.map(|passage| passage.quote))
}

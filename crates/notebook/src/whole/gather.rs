use std::cmp::Reverse;
use std::collections::HashSet;

use wordperch_contract::types::NoteScrap;
use wordperch_core::utf16;
use wordperch_notebook_api::{KeptNote, KnownPage, Ports, Whole};
use wordperch_store::{Connection, Result, Sqlite};

use super::{BOOK, PART};
use crate::model::{clip, written};
use crate::read::{self, Only};
use crate::tidy::{Held, held_pages, operation, spread_passages};
use crate::{journal, model, record};

const SCRAPS: usize = 120;
const NOTES: usize = 160;
const UNITS: usize = 36_000;
const LINE: usize = 240;

fn weight(scrap: &NoteScrap) -> usize {
    let said = usize::from(!utf16::is_blank(&scrap.text));
    said * 2 + usize::from(scrap.kind == "question")
}

fn chosen(mut scraps: Vec<NoteScrap>) -> Vec<NoteScrap> {
    scraps.sort_by_key(|scrap| (Reverse(weight(scrap)), Reverse(scrap.created_at)));
    let mut room = UNITS / 2;
    scraps.truncate(SCRAPS);
    scraps.retain(|scrap| {
        let size = [&scrap.quote, &scrap.text].map(|text| utf16::utf16_len(text).min(LINE * 2));
        let size: usize = size.iter().sum();
        let fits = size <= room;
        room -= if fits { size } else { 0 };
        fits
    });
    scraps.sort_by(|a, b| (a.chapter, a.created_at, &a.id).cmp(&(b.chapter, b.created_at, &b.id)));
    scraps
}

fn notes(held: Vec<Held>) -> Vec<KeptNote> {
    let mut notes: Vec<KeptNote> = held
        .into_iter()
        .filter(|held| held.page.kind != "story")
        .flat_map(|Held { page, chapter }| {
            let KnownPage {
                id,
                title,
                kind,
                blocks,
                ..
            } = page;
            blocks.into_iter().map(move |block| KeptNote {
                page: id.clone(),
                title: clip(&title, LINE),
                kind: kind.clone(),
                chapter: block
                    .sources
                    .iter()
                    .filter_map(|source| source.chapter)
                    .max()
                    .or(chapter),
                block,
            })
        })
        .filter(|note| !utf16::is_blank(&note.block.text) && !matches!(note.block.kind.as_str(), "link" | "heading"))
        .collect();
    notes.sort_by_key(|note| !note.block.by_reader);
    notes.truncate(NOTES);
    let mut room = UNITS / 2;
    notes.retain(|note| {
        let size = utf16::utf16_len(&note.block.text).min(LINE * 2);
        let fits = size <= room;
        room -= if fits { size } else { 0 };
        fits
    });
    notes.sort_by_key(|note| note.chapter);
    notes
}

pub(super) fn page_of<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<String>> {
    let books = read::same_books::<P>(db, reader, book)?;
    let only = Only {
        books: Some(&books),
        kind: Some(BOOK),
        ..Only::default()
    };
    let pages = read::listed(db, reader, &only, 1)?.pages;
    Ok(pages.into_iter().next().map(|page| page.id))
}

pub(crate) fn whole<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    finished: i64,
) -> Result<Option<Whole>> {
    let work = P::work(db, book)?;
    let reached = journal::reached::<P>(db, reader, &work)?;
    let kept = reached.len();
    let scraps = chosen(reached);
    let Some(place) = P::here(db, reader, &work)? else {
        return Ok(None);
    };
    let books = read::same_books::<P>(db, reader, &work)?;
    let (ours, held): (Vec<Held>, Vec<Held>) = held_pages::<P>(db, reader, &books)?
        .into_iter()
        .partition(|held| held.page.kind == BOOK);
    let page = ours.into_iter().next().map(|held| held.page);
    if let Some(page) = &page
        && model::blocks(db, &page.id)?.len() != page.blocks.len()
    {
        return Ok(None);
    }
    let notes = notes(held);
    if scraps.is_empty() && notes.is_empty() {
        return Ok(None);
    }
    let reading = P::reading(db, reader, &work, &[])?;
    let excerpts = spread_passages(&reading, &scraps);
    let taken_out = match &page {
        Some(page) => record::taken_out(db, &page.id)?,
        None => Vec::new(),
    };
    let ids: Vec<&str> = scraps
        .iter()
        .map(|scrap| scrap.id.as_str())
        .chain(notes.iter().map(|note| note.block.id.as_str()))
        .collect();
    let revision = page.as_ref().map_or(0, |page| page.revision);
    let when = format!("{BOOK}/{finished}/{revision}");
    let seen: HashSet<&str> = ids.iter().copied().collect();
    Ok(Some(Whole {
        operation: operation(&[reader, &work, &when], seen.into_iter().collect()),
        title: P::title(db, &work)?,
        about: record::taken_for(db, reader, &written(&books)?)?,
        book: work,
        place,
        kept,
        scraps,
        notes,
        excerpts,
        reading,
        page: page.map(kept_parts),
        taken_out,
    }))
}

fn kept_parts(mut page: KnownPage) -> KnownPage {
    page.blocks
        .retain(|block| block.by_reader || block.fields.contains_key(PART));
    page
}

use std::collections::HashSet;

use rusqlite::Connection;
use wordperch_contract::types::{BookJournal, NoteUnnumbered};
use wordperch_notebook_api::Ports as _;
use wordperch_reading_api::printed::{Printed as _, Stretch};
use wordperch_store::Result;

use crate::{Ports, Services};

fn told(journal: &BookJournal) -> HashSet<&str> {
    let pages = journal.pages.iter().map(|page| (page.chapter, &page.chapter_title));
    let questions = journal
        .questions
        .iter()
        .map(|asked| (asked.chapter, &asked.chapter_title));
    let scraps = journal.scraps.iter().map(|scrap| (scrap.chapter, &scrap.chapter_title));
    let all = pages.chain(questions).chain(scraps);
    all.filter_map(|(number, title)| title.as_deref().filter(|_| number.is_none()))
        .collect()
}

fn between(stretches: Vec<Stretch>, told: &HashSet<&str>) -> Vec<NoteUnnumbered> {
    let mut after = None;
    let mut placed: Vec<NoteUnnumbered> = Vec::new();
    for stretch in stretches {
        if let Some(number) = stretch.number {
            after = after.max(Some(i64::from(number)));
            continue;
        }
        let title = stretch.title.filter(|title| told.contains(title.as_str()));
        if let Some(title) = title.filter(|title| placed.iter().all(|known| &known.title != title)) {
            placed.push(NoteUnnumbered { title, after });
        }
    }
    placed
}

pub(super) fn placed<S: Services>(db: &Connection, reader: &str, mut journal: BookJournal) -> Result<BookJournal> {
    let told = told(&journal);
    if !told.is_empty()
        && let Some(here) = Ports::<S>::here(db, reader, &journal.book)?
    {
        let mut found = S::ReadingPrinted::stretches(db, std::slice::from_ref(&here.edition))?;
        journal.unnumbered = between(found.remove(&here.edition).unwrap_or_default(), &told);
    }
    Ok(journal)
}

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use wordperch_contract::types::{NoteBlock, NotePage};
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ask::ask_terms;
use wordperch_intelligence_api::rules::spaces::{DELETED_NOTE_LABEL, NOTE_LABEL, quoted};
use wordperch_intelligence_api::spaces::{Ledger, NoteLine, SharedLedger, TeamBook, open};
use wordperch_intelligence_api::tasks::model::{Message, Part};
use wordperch_library_api::catalog::Catalog as _;
use wordperch_library_api::works::Works as _;
use wordperch_notebook_api::{Notebook as _, Recall, Recalled};
use wordperch_store::{Error, Result, Store};

use crate::{Ports, Services};

const CHARS: usize = 1_500;
const LINE: usize = 240;
const TITLE: usize = 80;

#[derive(Debug, Clone, Copy)]
pub(in crate::api) enum Noted<'a> {
    Written(&'a SharedLedger),
    Spoken,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::api) enum Around<'a> {
    Anything,
    Book(&'a str),
    Project(&'a [TeamBook]),
}

fn told(line: &Recalled, key: Option<&str>, other: Option<&str>) -> String {
    let mut about = Vec::new();
    if !line.title.is_empty() {
        about.push(quoted(&line.title, TITLE));
    }
    if line.by_reader {
        about.push("in the reader's own words".to_owned());
    }
    if let Some(chapter) = line.chapter {
        about.push(format!("chapter {chapter}"));
    }
    if let Some(book) = other {
        about.push(book.to_owned());
    }
    let key = key.map_or_else(String::new, |key| format!("[{key}] "));
    let about = if about.is_empty() {
        String::new()
    } else {
        format!("{}: ", about.join(", "))
    };
    format!("- {key}{about}{}", quoted(&line.text, LINE))
}

pub(in crate::api) fn notes<S: Services>(
    db: &Connection,
    reader: &str,
    around: Around<'_>,
    question: &str,
    way: Noted<'_>,
) -> Result<Option<String>> {
    let book = if let Around::Book(book) = around {
        Some(book)
    } else {
        None
    };
    let recall = Recall {
        book: book.map(str::to_owned),
        words: ask_terms(question),
    };
    let work = |book: &str| S::LibraryWorks::canonical(db, book);
    let own = book.map(work).transpose()?;
    let team = if let Around::Project(team) = around {
        Some(
            team.iter()
                .map(|book| work(&book.id))
                .collect::<rusqlite::Result<HashSet<_>>>()?,
        )
    } else {
        None
    };
    let mut lines = Vec::new();
    let mut room = CHARS;
    for line in S::Notebook::recalled::<Ports<S>>(db, reader, &recall)? {
        let mut others = Vec::new();
        for rested in &line.rests_on {
            if Some(work(rested)?) != own {
                others.push(rested.clone());
            }
        }
        let about = line.rests_on.iter().chain(&line.book).map(|book| work(book));
        let about = about.collect::<rusqlite::Result<HashSet<_>>>()?;
        if team
            .as_ref()
            .is_some_and(|team| about.is_empty() || !about.is_subset(team))
        {
            continue;
        }
        let other = line.book.as_ref().filter(|book| others.contains(book));
        let other = other.map(|book| S::LibraryCatalog::title(db, book)).transpose()?;
        let other = other.map(|title| match &team {
            Some(_) => format!("from {}", quoted(&title, TITLE)),
            None => format!("from another book, {}", quoted(&title, TITLE)),
        });
        let Noted::Written(ledger) = way else {
            let said = told(&line, None, other.as_deref());
            let size = utf16::utf16_len(&said) + 1;
            if others.is_empty() && size <= room {
                room -= size;
                lines.push(said);
            }
            continue;
        };
        let mut ledger = open(ledger);
        let key = format!("n{}", ledger.notes.len() + 1);
        let said = told(&line, Some(&key), other.as_deref());
        let size = utf16::utf16_len(&said) + 1;
        if size > room {
            continue;
        }
        room -= size;
        ledger.note(NoteLine {
            page: line.page,
            block: line.block,
            title: line.title,
            text: line.text,
        });
        ledger.drew_on.extend(others);
        if let Around::Project(team) = around {
            draw_on_team(&mut ledger, team, &about, work)?;
        }
        lines.push(said);
    }
    Ok((!lines.is_empty()).then(|| lines.join("\n")))
}

fn draw_on_team(
    ledger: &mut Ledger,
    team: &[TeamBook],
    about: &HashSet<String>,
    work: impl Fn(&str) -> rusqlite::Result<String>,
) -> Result<()> {
    for book in team {
        if about.contains(&work(&book.id)?) {
            ledger.draws_on(&book.id);
        }
    }
    Ok(())
}

fn kept_page<S: Services>(db: &Connection, reader: &str, id: &str) -> Result<Option<NotePage>> {
    match S::Notebook::page(db, reader, id) {
        Ok(page) => Ok(Some(page)),
        Err(Error::Failure(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

fn line_of<'a>(page: &'a NotePage, block: Option<&str>) -> Option<(&'a str, &'a NoteBlock)> {
    let line = page.blocks.iter().find(|line| Some(line.id.as_str()) == block)?;
    Some((page.page.title.as_str(), line))
}

pub(super) fn name_notes<S: Services>(store: &Store, reader: &str, messages: &mut [Message]) -> Result<()> {
    store.read(|db| name_each::<S>(db, reader, messages))
}

fn name_each<S: Services>(db: &Connection, reader: &str, messages: &mut [Message]) -> Result<()> {
    let mut pages = HashMap::new();
    for part in messages.iter_mut().flat_map(|message| &mut message.parts) {
        let Part::Citation {
            label,
            quote,
            origin: Some(origin),
            page,
            block,
            ..
        } = part
        else {
            continue;
        };
        let Some(id) = page.clone().filter(|_| origin == "note") else {
            continue;
        };
        if !pages.contains_key(&id) {
            pages.insert(id.clone(), kept_page::<S>(db, reader, &id)?);
        }
        let held = pages.get(&id).and_then(Option::as_ref);
        let line = held.and_then(|page| line_of(page, block.as_deref()));
        if let Some((title, line)) = line {
            let named = if utf16::is_blank(title) { NOTE_LABEL } else { title };
            named.clone_into(label);
            *quote = Some(utf16::take(&line.text, LINE).into_owned());
        } else {
            DELETED_NOTE_LABEL.clone_into(label);
            (*quote, *page, *block) = (None, None, None);
        }
    }
    Ok(())
}

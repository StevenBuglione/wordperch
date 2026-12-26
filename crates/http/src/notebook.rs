use std::collections::BTreeMap;

use rusqlite::Connection;
use wordperch_core::utf16::from_units;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::rules::ask::ask_passages;
use wordperch_intelligence_api::rules::scope::Passage;
use wordperch_intelligence_api::spaces::{Fence, SpacesCalls as _};
use wordperch_library_api::catalog::Catalog as _;
use wordperch_library_api::events::Events as _;
use wordperch_library_api::notes::{Note, Notes as _};
use wordperch_library_api::works::Works as _;
use wordperch_notebook_api::{Asked, NotedBook, Passage as Read, Place, Reading, Spot};
use wordperch_store::{Result, Sqlite};

use crate::{Ports, Services};

const LOOKED_UP: usize = 3;

fn passage(passage: Passage, numbered: bool) -> Read {
    Read {
        chapter: Some(passage.chapter)
            .filter(|&chapter| numbered && chapter > 0)
            .map(i64::from),
        href: passage.href,
        start: passage.start.into(),
        end: passage.end.into(),
        text: from_units(&passage.text),
    }
}

fn fence(place: &Place) -> Fence {
    Fence {
        book: place.book.clone(),
        edition: place.edition.clone(),
        section: place.section,
        offset: place.offset,
    }
}

impl<S: Services> wordperch_notebook_api::Ports<Sqlite> for Ports<S> {
    fn work(db: &Connection, book: &str) -> Result<String> {
        Ok(S::LibraryWorks::canonical(db, book)?)
    }

    fn title(db: &Connection, book: &str) -> Result<String> {
        Ok(S::LibraryCatalog::title(db, book)?)
    }

    fn private(db: &Connection, reader: &str, book: &str) -> Result<bool> {
        Ok(S::LibraryEvents::private_book(db, reader, book)?)
    }

    fn noted_books(db: &Connection, reader: &str) -> Result<Vec<NotedBook>> {
        let books = S::LibraryNotes::noted_books(db, reader)?.into_iter();
        Ok(books
            .map(|noted| NotedBook {
                book: noted.book,
                notes: noted.notes,
                updated_at: noted.updated_at.saturating_mul(1_000),
            })
            .collect())
    }

    fn notes(db: &Connection, reader: &str, book: &str) -> Result<Vec<Note>> {
        Ok(S::LibraryNotes::for_book(db, reader, book)?)
    }

    fn asked(db: &Connection, reader: &str, book: &str, by: Option<&Place>) -> Result<Vec<Asked>> {
        let asked = S::AiSpaces::asked(db, reader, book, by.map(fence).as_ref())?.into_iter();
        Ok(asked
            .map(|asked| Asked {
                message: asked.message,
                thread: asked.thread,
                text: asked.text,
                href: asked.href,
                start: asked.start,
                chapter: asked.chapter,
                created_at: asked.created_at,
            })
            .collect())
    }

    fn here(db: &Connection, reader: &str, book: &str) -> Result<Option<Place>> {
        Ok(S::AiSpaces::fence::<Self>(db, reader, book)?.map(|at| Place {
            book: at.book,
            edition: at.edition,
            section: at.section,
            offset: at.offset,
        }))
    }

    fn carried(db: &Connection, place: &Place, edition: &str) -> Result<Option<Spot>> {
        S::AiSpaces::carried::<Self>(db, &fence(place), edition)
    }

    fn reading(db: &Connection, reader: &str, book: &str, questions: &[&str]) -> Result<Reading> {
        let Some(here) = S::AiSpaces::fence::<Self>(db, reader, book)? else {
            return Ok(Reading::default());
        };
        let mut scope = S::AiScope::read_scope::<Self>(db, reader, &here.edition, book)?;
        let ends: Vec<(String, i32)> = scope.passages.iter().map(|p| (p.href.clone(), p.end)).collect();
        let mut passed = S::AiSpaces::places::<Self>(db, &here, &ends)?.into_iter();
        scope.passages.retain(|_| passed.next().unwrap_or(false));
        let mut read: BTreeMap<String, i32> = BTreeMap::new();
        for passage in &scope.passages {
            let end = read.entry(passage.href.clone()).or_default();
            *end = passage.end.max(*end);
        }
        let found = questions
            .iter()
            .map(|asked| ask_passages(&scope, asked, LOOKED_UP, None));
        Ok(Reading {
            found: found.collect(),
            unread: S::AiScope::unread(db, &here.edition, &read)?,
            read: scope
                .passages
                .into_iter()
                .map(|read| passage(read, scope.numbered))
                .collect(),
        })
    }

    fn passed(db: &Connection, here: &Place, ends: &[(String, i32)]) -> Result<Vec<bool>> {
        S::AiSpaces::places::<Self>(db, &fence(here), ends)
    }
}

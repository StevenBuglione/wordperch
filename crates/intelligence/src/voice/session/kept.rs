use serde_json::{Value, json};
use wordperch_intelligence_api::spaces::Space;
use wordperch_intelligence_api::voice::Place;
use wordperch_library_api::ReaderEdition;
use wordperch_library_api::bookmarks::{self, Bookmarks as _};
use wordperch_library_api::notes::{self, Notes as _};
use wordperch_store::{Error, Result};

use super::acting::{Acting, Did};
use super::frames::{FAILED, code, failed, outcome, unclear};
use crate::tasks::model::Event;
use crate::voice::commands::{Kept, Unclear};
use crate::voice::places;
use crate::voice::receipts::{self, Saving};

impl Acting<'_> {
    pub(super) fn note<C: crate::Config>(&mut self, id: &str, edition: &str, input: &notes::Input) -> Result<Value> {
        let now = wordperch_store::now();
        self.store.write(|tx| {
            let note = C::Notes::insert(tx, self.reader, self.book, edition, input, now)?;
            receipts::record(tx, &self.saving(id, Kept::Note, &note.id, true), now)
        })?;
        self.saved::<C>(id, Kept::Note, true)
    }

    pub(super) fn bookmark<C: crate::Config>(
        &mut self,
        id: &str,
        edition: &str,
        spoken_at: Option<&Place>,
    ) -> Result<Value> {
        let Some(at) = spoken_at else {
            return Ok(unclear(Unclear::Passage));
        };
        let Some(excerpt) = self.store.read(|db| places::excerpt(db, edition, at))? else {
            return Ok(unclear(Unclear::Passage));
        };
        let input = bookmarks::Input {
            href: at.href.clone(),
            offset: at.offset,
            excerpt,
        };
        C::Bookmarks::validate(&input)?;
        let now = wordperch_store::now();
        let made = self.store.write(|tx| {
            let held = C::Bookmarks::for_book(tx, self.reader, self.book)?;
            let made = !held
                .iter()
                .any(|mark| mark.href == input.href && mark.offset == input.offset);
            let chapter = C::Notes::chapter(tx, edition, &input.href)?;
            let to = ReaderEdition {
                principal: self.reader,
                book: self.book,
                edition,
            };
            let mark = C::Bookmarks::insert(tx, to, &input, chapter, now)?;
            receipts::record(tx, &self.saving(id, Kept::Bookmark, &mark.id, made), now)?;
            Ok::<_, Error>(made)
        })?;
        self.saved::<C>(id, Kept::Bookmark, made)
    }

    fn saving<'s>(&'s self, id: &'s str, kind: Kept, target: &'s str, made: bool) -> Saving<'s> {
        Saving {
            id,
            reader: self.reader,
            book: self.book,
            kind,
            target,
            made,
        }
    }

    fn saved<C: crate::Config>(&mut self, id: &str, kind: Kept, made: bool) -> Result<Value> {
        let there = self.store.read(|db| {
            let receipt = receipts::find(db, self.reader, id, wordperch_store::now())?;
            Ok::<_, Error>(match kind {
                Kept::Note => C::Notes::one(db, self.reader, &receipt.target)?.is_some(),
                Kept::Bookmark => C::Bookmarks::for_book(db, self.reader, self.book)?
                    .iter()
                    .any(|mark| mark.id == receipt.target),
            })
        })?;
        if !there {
            return Err(Error::Failure(FAILED));
        }
        if made {
            self.changed();
            let saved = id.to_owned();
            self.did(id, Did::Saved { id: saved, kind });
        }
        let state = if made { "saved" } else { "already" };
        Ok(outcome(id, kind.name(), state, json!({"undo": made})))
    }

    fn changed(&self) {
        self.tasks
            .announce(self.reader, Event::Space(Space::Book(self.book.to_owned())));
    }

    pub(super) fn undo<C: crate::Config>(&mut self, id: &str, wanted: Option<Kept>) -> Value {
        let (saved, kind) = match self.undoes(id) {
            Some(Did::Saved { id, kind }) if wanted.is_none_or(|wanted| wanted == *kind) => (id.clone(), *kind),
            _ => return failed(id, "undo", "voice_nothing_to_undo"),
        };
        let now = wordperch_store::now();
        let undone = self.store.write(|tx| receipts::undo::<C>(tx, self.reader, &saved, now));
        match undone {
            Ok(_) => {
                self.last = None;
                self.changed();
                outcome(&saved, kind.name(), "undone", Value::Null)
            }
            Err(error) => failed(&saved, "undo", code(&error)),
        }
    }
}

use crate::api::catalog::Reader;
use crate::hosts::Ticket;
use crate::{Ports, Services};
use rusqlite::Connection;
use std::sync::Arc;
use wordperch_core::language::Language;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::rules::study::{StudyRequest, StudySource};
use wordperch_intelligence_api::study::operations::{STALE, Ticket as _};
use wordperch_intelligence_api::study::store::StoreCalls as _;
use wordperch_store::{Error, Result, now};

#[derive(Clone)]
pub(super) struct Check<S: Services> {
    pub(super) reader: Reader,
    pub(super) book: String,
    pub(super) edition: String,
    pub(super) input: StudyRequest,
    pub(super) sources: Vec<StudySource>,
    pub(super) up_to: Option<i32>,
    pub(super) revision: i32,
    pub(super) choice: Option<wordperch_intelligence_api::gate::Choice>,
    pub(super) ticket: Option<Arc<Ticket<S>>>,
    pub(super) original: Option<Arc<Ticket<S>>>,
    pub(super) language: Language,
}

impl<S: Services> Check<S> {
    pub(super) fn validate(&self, db: &Connection, live: bool) -> Result<()> {
        if let Some(original) = &self.original {
            super::original_holds::<S>(db, &self.reader.grant.id, &self.book, original, self.choice.is_some())?;
        }
        if live && let Some(ticket) = &self.ticket {
            ticket.ensure_live(now())?;
        }
        let id = &self.reader.grant.id;
        super::current::<S>(db, &self.reader, &self.book, &self.edition)?;
        if let Some(choice) = &self.choice {
            S::AiLedger::check(db, id, Some(&self.book), choice)?;
        }
        let reading = S::AiScope::read_scope::<Ports<S>>(db, id, &self.edition, &self.book)?;
        let sources = S::AiScope::sources::<Ports<S>>(db, &self.edition, &reading, &self.input.sources())?;
        if reading.up_to != self.up_to || sources != self.sources {
            return Err(Error::Failure("invalid_question"));
        }
        if self.ticket.is_some()
            && self.input.mode == "quiz"
            && S::AiStudyStore::load(db, id, &self.book, &self.edition)?.revision != self.revision
        {
            return Err(Error::Failure(STALE));
        }
        Ok(())
    }
}

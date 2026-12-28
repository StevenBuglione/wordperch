use crate::hosts::Ticket;
use std::sync::Arc;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::study::operations::{STALE, Ticket as _};
use wordperch_intelligence_api::study::store::StoreCalls as _;
use wordperch_library_api::notes::Notes as _;

use rusqlite::Connection;
use wordperch_intelligence_api::rules::study::StudyPage;

use wordperch_store::{Error, Result, now};

use super::super::{Api, Stop};
use super::run::start;
use super::{Emit, Planned, require_current};
use crate::api::book::with_book;
use crate::api::catalog::Reader;
use crate::{Ports, Services};

pub(in crate::api::study_ops) async fn recheck<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ticket: &Arc<Ticket<S>>,
    page: StudyPage,
    review: bool,
) -> std::result::Result<StudyPage, Stop> {
    let book = ticket.book();
    with_book(api, reader, book).await?;
    let (r, t) = (reader.clone(), Arc::clone(ticket));
    Ok(api
        .db(move |store| store.read(|db| rechecked::<S>(db, &r, &t, page, review)))
        .await?)
}

pub(super) fn rechecked<S: Services>(
    db: &Connection,
    reader: &Reader,
    ticket: &Ticket<S>,
    page: StudyPage,
    review: bool,
) -> Result<StudyPage> {
    let stale = || Error::Failure(STALE);
    let (id, book) = (&reader.grant.id, &ticket.book());
    require_current::<S>(db, reader, now())?;
    if S::LibraryNotes::edition_for(db, id, book)?.as_deref() != Some(ticket.edition()) {
        return Err(stale());
    }
    let reading = S::AiScope::read_scope::<Ports<S>>(db, id, ticket.edition(), book)?;
    if !page.authorized(&reading) || page.session.is_none() && page.up_to != reading.up_to {
        return Err(stale());
    }
    if page.session.is_none() {
        let sources = S::AiScope::sources::<Ports<S>>(db, ticket.edition(), &reading, &ticket.request().sources())?;
        return if page.sources == sources {
            Ok(page)
        } else {
            Err(stale())
        };
    }
    let history = S::AiStudyStore::load(db, id, book, ticket.edition())?;
    if review && history.active.is_none() && history.last_session == page.session {
        let grades = ticket.final_grades().ok_or_else(stale)?;
        if grades.len() != page.questions.len() || !grades.starts_with(&page.results) {
            return Err(stale());
        }
        return Ok(StudyPage {
            results: grades,
            record: history.record,
            ..page
        });
    }
    let active = history.active.ok_or_else(stale)?;
    if active.session != page.session
        || active.sources != page.sources
        || active.questions != page.questions
        || !active.results.starts_with(&page.results)
    {
        return Err(stale());
    }
    if review {
        return if active.results.is_empty() {
            Err(stale())
        } else {
            Ok(active)
        };
    }
    if active.results == page.results {
        Ok(page)
    } else {
        Err(stale())
    }
}

pub(in crate::api::study_ops) async fn execute<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    ticket: Arc<Ticket<S>>,
    planned: Planned<S>,
    emit: &Emit,
) -> std::result::Result<StudyPage, Stop> {
    if !ticket.acquire(&planned.proof, planned.dispatch, now())? {
        let page = ticket.wait().await?;
        let page = recheck(api, reader, &ticket, page, false).await?;
        ticket.ensure_live(now())?;
        return Ok(page);
    }
    let ran = async {
        let page = start(api, reader, book, &planned, Some(Arc::clone(&ticket)), Some(emit)).await?;
        if !ticket.finished() {
            let page = recheck(api, reader, &ticket, page, false).await?;
            return Ok(ticket.publish(now(), || Ok(page))?);
        }
        Ok(page)
    }
    .await;
    if let Err(stop) = &ran {
        let stopped = matches!(stop, Stop::Fail(Error::Failure(code)) if *code == wordperch_intelligence_api::tasks::problems::STOPPED);
        let state = ticket.fail(stopped);
        if state != "completed"
            && ticket.dispatched()
            && let Some(operation) = ticket.request().operation_id.clone()
        {
            let reader = reader.grant.id.clone();
            drop(
                api.db(move |store| store.write(|tx| S::AiLedger::settle(tx, &reader, &operation, state, now())))
                    .await,
            );
        }
    }
    ran
}

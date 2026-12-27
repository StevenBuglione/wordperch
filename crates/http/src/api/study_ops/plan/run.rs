use crate::hosts::{Choice, Gated, Ticket};
use std::sync::Arc;
use wordperch_core::language::Language;
use wordperch_intelligence_api::assistant::asking::AskingCalls as _;
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::study::cache::Cache as _;
use wordperch_intelligence_api::study::model::ModelCalls as _;
use wordperch_intelligence_api::study::operations::Ticket as _;
use wordperch_intelligence_api::study::store::StoreCalls as _;

use rusqlite::Connection;
use wordperch_intelligence_api::rules::ask::study_sources;
use wordperch_intelligence_api::rules::study::{Progress, StudyDraft, StudyHistory, StudyPage, build_study_page};
use wordperch_intelligence_api::tasks::problems::UNUSABLE;
use wordperch_providers_api::task as gate_task;

use wordperch_store::{Error, Result, now};

use super::super::{Api, Stop};
use super::check::Check;
use super::{Emit, Planned, Studying, Work};
use crate::api::book::with_book;
use crate::api::catalog::Reader;
use crate::api::running;
use crate::{Ports, Services};

pub(in crate::api::study_ops) async fn start<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    planned: &Planned<S>,
    ticket: Option<Arc<Ticket<S>>>,
    emit: Option<&Emit>,
) -> std::result::Result<StudyPage, Stop> {
    let Some(work) = &planned.work else {
        return Ok(planned.preview.clone());
    };
    let check = Check {
        reader: reader.clone(),
        book: book.to_owned(),
        edition: planned.edition.clone(),
        input: work.input.clone(),
        sources: work.sources.clone(),
        up_to: work.up_to,
        revision: work.history.revision,
        choice: planned.choice.as_ref().map(|c| c.gate().clone()),
        ticket,
        original: planned.original.clone(),
        language: planned.language,
    };
    let draft = match (&work.cached, &planned.choice) {
        (Some(cached), _) => Some(cached.clone()),
        (None, Some(choice)) => Some(Box::pin(written(api, &check, work, choice, emit)).await?),
        (None, None) => None,
    };
    let ready = draft.as_ref().map_or_else(
        || work.page.clone(),
        |draft| {
            let summary = work.history.summary();
            build_study_page(
                &work.input,
                work.up_to,
                &work.sources,
                Some(draft),
                Progress::new(&summary, work.history.record.complete).numbered(work.numbered),
            )
        },
    );
    if draft.is_some() && !ready.generated() {
        return Err(Stop::Fail(Error::Failure(UNUSABLE)));
    }
    let page = StudyPage {
        cached: work.cached.is_some(),
        ..ready
    };
    if planned.choice.is_some() {
        with_book(api, reader, book).await?;
    }
    let outcome = Outcome {
        fresh: planned.choice.is_some() && work.cached.is_none(),
        dispatched: check.ticket.as_ref().is_some_and(|t| t.dispatched()),
    };
    let history = work.history.clone();
    let published = api
        .db(move |store| {
            let commit = || store.write(|tx| published::<S>(tx, &check, page.clone(), &history, outcome));
            match &check.ticket {
                None => commit(),
                Some(ticket) => ticket.publish(now(), commit),
            }
        })
        .await?;
    if let Some(draft) = draft {
        api.study.cache.put(&work.key, &reader.grant.id, book, draft);
    }
    Ok(published)
}

#[derive(Clone, Copy)]
pub(super) struct Outcome {
    fresh: bool,
    dispatched: bool,
}

pub(super) fn published<S: Services>(
    tx: &Connection,
    check: &Check<S>,
    page: StudyPage,
    history: &StudyHistory,
    outcome: Outcome,
) -> Result<StudyPage> {
    check.validate(tx, false)?;
    commit::<S>(tx, check, page, history, |tx, reach| {
        let (id, at) = (&check.reader.grant.id, now());
        if outcome.dispatched
            && let Some(operation) = &check.input.operation_id
        {
            S::AiLedger::settle(tx, id, operation, "completed", at)?;
        }
        if outcome.fresh {
            S::AiAsking::record_ask::<Ports<S>>(
                tx,
                id,
                &check.book,
                asked(&check.input.mode, check.language),
                check.input.chapter.or(reach),
                at,
            )?;
        }
        Ok(())
    })
}

fn asked(mode: &str, language: Language) -> &'static str {
    match mode {
        "quiz" => language.pick("Quiz me", "Ponme a prueba"),
        "explain" => language.pick("Explain a highlight", "Explica un resaltado"),
        _ => language.pick("Recap my reading", "Resume mi lectura"),
    }
}

pub(super) async fn written<S: Services>(
    api: &Arc<Api<S>>,
    check: &Check<S>,
    work: &Work,
    choice: &Choice<S>,
    emit: Option<&Emit>,
) -> std::result::Result<StudyDraft, Stop> {
    let tasks = running::tasks(api)?;
    let library = Studying {
        api: Arc::clone(api),
        check: check.clone(),
    };
    let gated = Gated::<S> {
        tasks: &tasks,
        current: None,
        link: None,
        library: &library,
        runs: running::RUNS,
    };
    let reader = &check.reader.grant.id;
    let mut task = wordperch_intelligence_api::study::model::task_request(
        reader,
        &work.input,
        &work.sources,
        &work.history.record.weak,
    );
    let call = wordperch_intelligence_api::gate::Call {
        reader: reader.clone(),
        book: Some(check.book.clone()),
        task: work.input.mode.clone(),
        choice: choice.gate().clone(),
        operation: work.input.operation_id.clone(),
        title: None,
        compares: check.ticket.as_ref().and_then(|t| {
            let ticket = wordperch_intelligence_api::gate::Ticket {
                needs_confirmation: t.needs_confirmation(),
                confirmed: t.confirmed(),
            };
            t.request().compare_to.clone().map(|id| (id, ticket))
        }),
        study: wordperch_intelligence_api::gate::dispatching(check.ticket.clone()),
    };
    let Some(emit) = emit else {
        return Ok(S::AiStudyModel::written::<Ports<S>>(&gated, choice.route().as_ref(), call, task).await?);
    };
    let (sender, mut partials) = tokio::sync::mpsc::unbounded_channel();
    let grounding = task.clone();
    task.progress = Some(Arc::new(move |draft: &gate_task::Draft| {
        if let Some(partial) = wordperch_intelligence_api::study::model::partial(&grounding, draft) {
            drop(sender.send(partial));
        }
    }));
    let mut run = Box::pin(S::AiStudyModel::written::<Ports<S>>(
        &gated,
        choice.route().as_ref(),
        call,
        task,
    ));
    let mut shown = 0;
    loop {
        tokio::select! {
            biased;
            Some(partial) = partials.recv() => shown = show(api, check, work, &partial, shown, emit).await?,
            written = &mut run => {
                while let Ok(partial) = partials.try_recv() {
                    shown = show(api, check, work, &partial, shown, emit).await?;
                }
                return Ok(written?);
            }
        }
    }
}

pub(super) async fn show<S: Services>(
    api: &Arc<Api<S>>,
    check: &Check<S>,
    work: &Work,
    partial: &StudyDraft,
    shown: usize,
    emit: &Emit,
) -> std::result::Result<usize, Stop> {
    let summary = work.history.summary();
    let complete = work.history.record.complete;
    let frame = build_study_page(
        &work.input,
        work.up_to,
        &work.sources,
        Some(partial),
        Progress::new(&summary, complete).numbered(work.numbered),
    );
    let count = frame.blocks.iter().filter(|b| b.ai).count();
    if count <= shown {
        return Ok(shown);
    }
    with_book(api, &check.reader, &check.book).await?;
    let (checked, page) = (check.clone(), frame.clone());
    api.db(move |store| {
        store.read(|db| {
            checked.validate(db, true)?;
            let reading =
                S::AiScope::read_scope::<Ports<S>>(db, &checked.reader.grant.id, &checked.edition, &checked.book)?;
            if page.authorized(&reading) {
                Ok(())
            } else {
                Err(Error::Failure("invalid_question"))
            }
        })
    })
    .await?;
    if let Some(ticket) = &check.ticket {
        ticket.ensure_live(now())?;
    }
    drop(emit.send(StudyPage {
        preparing: true,
        ..frame
    }));
    Ok(count)
}

pub(super) fn commit<S: Services>(
    tx: &Connection,
    check: &Check<S>,
    page: StudyPage,
    history: &StudyHistory,
    kept: impl FnOnce(&Connection, Option<i32>) -> Result<()>,
) -> Result<StudyPage> {
    let (reader, book, edition, input) = (&check.reader.grant.id, &check.book, &check.edition, &check.input);
    let now_reading = S::AiScope::read_scope::<Ports<S>>(tx, reader, edition, book)?;
    if !page.authorized(&now_reading)
        || input.note_id.is_some() && study_sources(&now_reading, &input.sources()) != check.sources
    {
        return Err(Error::Failure("invalid_question"));
    }
    kept(tx, check.up_to)?;
    if input.mode != "quiz" || page.questions.is_empty() {
        return Ok(page);
    }
    let latest = S::AiStudyStore::load(tx, reader, book, edition)?;
    if latest.revision != history.revision {
        return Ok(latest
            .active
            .clone()
            .filter(|a| a.authorized(&now_reading))
            .unwrap_or_else(|| StudyPage {
                record: latest.summary(),
                ..StudyPage::of("progress").saying("study_quiz_changed", "Your quiz changed on another device.")
            }));
    }
    let fresh = StudyPage {
        session: Some(wordperch_store::uuid()?),
        record: latest.record.clone(),
        ..page
    };
    let next = StudyHistory {
        active: Some(fresh.clone()),
        revision: latest.revision + 1,
        ..latest
    };
    S::AiStudyStore::save(tx, reader, book, edition, &next)?;
    Ok(fresh)
}

#[cfg(test)]
mod tests {
    use super::{Language, asked};

    #[test]
    fn a_study_is_remembered_in_the_language_it_was_asked_in() {
        let said = |language| ["quiz", "explain", "recap"].map(|mode| asked(mode, language));
        assert_eq!(
            said(Language::English),
            ["Quiz me", "Explain a highlight", "Recap my reading"]
        );
        assert_eq!(
            said(Language::Spanish),
            ["Ponme a prueba", "Explica un resaltado", "Resume mi lectura"]
        );
    }
}

mod check;
mod compare;

use crate::hosts::{Cache, Choice, Gated, Operations, Ticket};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::asking::AskingCalls as _;
use wordperch_intelligence_api::assistant::models::{Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::providers::routes::AccountRoute as _;
use wordperch_intelligence_api::study::cache::Cache as _;
use wordperch_intelligence_api::study::model::ModelCalls as _;
use wordperch_intelligence_api::study::operations::{Operations as _, Owner, STALE, Ticket as _};
use wordperch_intelligence_api::study::store::StoreCalls as _;
use wordperch_library_api::notes::Notes as _;

use rusqlite::Connection;
use wordperch_intelligence_api::providers::task as gate_task;
use wordperch_intelligence_api::rules::ask::study_sources;
use wordperch_intelligence_api::rules::study::{
    Progress, StudyDraft, StudyHistory, StudyPage, StudyRequest, StudySource, build_study_page,
};
use wordperch_intelligence_api::study::compose;
use wordperch_intelligence_api::tasks::wire::{Mode, Wire};

use wordperch_store::{Error, Result, now};

use super::{Api, Stop, stale};
use crate::api::book::{with_book, with_book_titled};
use crate::api::catalog::Reader;
use crate::api::running;
use crate::{Ports, Services};
use check::Check;
use compare::compares_with;

pub(super) type Emit = tokio::sync::mpsc::UnboundedSender<StudyPage>;

pub(super) struct Planned<S: Services> {
    pub(super) preview: StudyPage,
    pub(super) edition: String,
    pub(super) proof: String,
    pub(super) dispatch: bool,
    choice: Option<Choice<S>>,
    work: Option<Work>,
    comparison_allowed: bool,
    cost: Option<wordperch_intelligence_api::study::operations::StudyCost>,
    original: Option<Arc<Ticket<S>>>,
}

struct Work {
    input: StudyRequest,
    sources: Vec<StudySource>,
    history: StudyHistory,
    page: StudyPage,
    up_to: Option<i32>,
    key: String,
    cached: Option<StudyDraft>,
}

impl<S: Services> Planned<S> {
    pub(super) fn ticket(&self) -> wordperch_intelligence_api::study::operations::Plan {
        wordperch_intelligence_api::study::operations::Plan {
            preview: self.preview.clone(),
            edition: self.edition.clone(),
            proof: self.proof.clone(),
            account: self.choice.as_ref().map(|c| {
                let declared = c.route().declaration();
                wordperch_intelligence_api::study::operations::Account {
                    choice: c.gate().clone(),
                    payer: declared.payer.to_owned(),
                    label: declared.label.to_owned(),
                }
            }),
            dispatch: self.dispatch,
            comparison_allowed: self.comparison_allowed,
            cost: self.cost.clone(),
        }
    }
}

struct Studying<S: Services> {
    api: Arc<Api<S>>,
    check: Check<S>,
}

impl<S: Services> wordperch_intelligence_api::gate::Library<wordperch_store::Sqlite> for Studying<S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async move {
            with_book_titled(&self.api, &self.check.reader, book)
                .await
                .map_err(running::error)
        })
    }

    fn evidence(&self, db: &Connection) -> Result<()> {
        self.check.validate(db, true)
    }
}

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_question"))
}

fn check(input: &StudyRequest) -> std::result::Result<(), Stop> {
    let len = |s: &str| wordperch_core::utf16::utf16_len(s);
    let resume = input.resume_only
        && (input.mode != "quiz"
            || input.choice.as_deref() != Some("source")
            || input.restart
            || input.note_id.is_some()
            || input.chapter.is_some()
            || input.compare_to.is_some());
    let shape = !["recap", "quiz", "explain", "grade", "progress"].contains(&input.mode.as_str())
        || !["quick", "standard", "deep"].contains(&input.depth.as_str())
        || !LENSES.contains(&input.lens.as_str())
        || !(1..=10).contains(&input.count)
        || input.note_id.as_deref().is_some_and(|n| !(1..=256).contains(&len(n)))
        || input.mode == "explain" && input.note_id.is_none()
        || input.picks.len() > 8
        || input.chapter.unwrap_or(1) < 1;
    let recap = (input.from.is_some() || input.person.is_some())
        && (input.mode != "recap" || input.chapter.is_some() || input.note_id.is_some())
        || input.from.unwrap_or(1) < 1
        || input
            .person
            .as_deref()
            .is_some_and(|p| wordperch_core::utf16::is_blank(p) || len(p) > 64 || p != wordperch_core::utf16::trim(p));
    if resume || shape || recap {
        Err(invalid())
    } else {
        Ok(())
    }
}

const LENSES: [&str; 7] = ["meaning", "simple", "context", "people", "reason", "analogy", "terms"];

pub(super) fn require_current<S: Services>(db: &Connection, reader: &Reader, now: i64) -> Result<()> {
    if S::AccountsReader::still_current(db, &reader.grant, &reader.connection, now)? {
        Ok(())
    } else {
        Err(Error::Failure("sign_in_required"))
    }
}

fn current<S: Services>(db: &Connection, reader: &Reader, book: &str, edition: &str) -> Result<()> {
    require_current::<S>(db, reader, now())?;
    if S::LibraryNotes::edition_for(db, &reader.grant.id, book)?.as_deref() == Some(edition) {
        Ok(())
    } else {
        Err(Error::Failure("sign_in_required"))
    }
}

fn encoded(value: &impl Wire) -> String {
    value.wire(Mode::Lean).to_string()
}

fn immediate<S: Services>(
    operations: &Operations<S>,
    reader: &Reader,
    book: &str,
    edition: &str,
    input: &StudyRequest,
    page: StudyPage,
) -> Planned<S> {
    let proof = operations.seal(&[
        "deterministic",
        edition,
        book,
        &reader.grant.id,
        &encoded(input),
        &encoded(&page),
    ]);
    Planned {
        preview: page,
        edition: edition.to_owned(),
        proof,
        dispatch: false,
        choice: None,
        work: None,
        comparison_allowed: false,
        cost: None,
        original: None,
    }
}

pub(super) async fn plan<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    operations: &Operations<S>,
    quote: bool,
) -> std::result::Result<Planned<S>, Stop> {
    check(input)?;
    with_book(api, reader, book).await?;
    let original = match &input.compare_to {
        Some(anchor) => Some(original(api, reader, book, input, anchor, operations)?),
        None => None,
    };
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    let existing = api
        .db(move |store| store.read(|db| Ok(S::LibraryNotes::edition_for(db, &p, &b)?)))
        .await?;
    if existing.is_none() && input.resume_only {
        return Err(stale());
    }
    if existing.is_none() && input.mode == "progress" {
        return Ok(Planned {
            preview: StudyPage::of("progress"),
            edition: String::new(),
            proof: String::new(),
            dispatch: false,
            choice: None,
            work: None,
            comparison_allowed: false,
            cost: None,
            original: None,
        });
    }
    let edition = match existing {
        Some(edition) => edition,
        None => crate::api::books::edition(api, reader, book).await?,
    };
    let (r, b, e) = (reader.clone(), book.to_owned(), edition.clone());
    let history = api
        .db(move |store| {
            store.read(|db| {
                current::<S>(db, &r, &b, &e)?;
                S::AiStudyStore::load(db, &r.grant.id, &b, &e)
            })
        })
        .await?;
    match input.mode.as_str() {
        "progress" => {
            let page = StudyPage {
                record: history.summary(),
                ..StudyPage::of("progress")
            };
            Ok(immediate(operations, reader, book, &edition, input, page))
        }
        "grade" => grade(api, reader, book, &edition, input, operations).await,
        _ => {
            let mut planned = plan_page(
                api,
                reader,
                book,
                (&edition, original.as_ref()),
                input,
                history,
                operations,
            )
            .await?;
            compared(api, reader, book, input, &mut planned, original, quote).await?;
            Ok(planned)
        }
    }
}

fn original<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    anchor: &str,
    operations: &Operations<S>,
) -> std::result::Result<Arc<Ticket<S>>, Stop> {
    let route = input
        .choice
        .as_deref()
        .is_some_and(|c| c.starts_with("local:") || c.starts_with("account:"));
    if !api.config.intelligence.comparisons
        || !["explain", "recap"].contains(&input.mode.as_str())
        || !wordperch_core::reading::shared::is_uuid(anchor)
        || !route
        || input.operation_id.as_deref() == Some(anchor)
    {
        return Err(stale());
    }
    let session = operations.session(&reader.grant.id, reader.grant.display, &reader.grant.session()?);
    let first = operations
        .lookup(Owner::new(&reader.grant.id, &session), anchor, Some(book), None, now())?
        .ok_or_else(stale)?;
    if comparable::<S>(&first, input, anchor) {
        Ok(first)
    } else {
        Err(stale())
    }
}

pub(super) fn comparable<S: Services>(first: &Ticket<S>, input: &StudyRequest, anchor: &str) -> bool {
    let Some(account) = &first.account() else {
        return false;
    };
    let again = StudyRequest {
        choice: input.choice.clone(),
        operation_id: input.operation_id.clone(),
        compare_to: Some(anchor.to_owned()),
        ..first.request().clone()
    };
    first.comparison_allowed()
        && input.choice.as_deref() != Some(account.choice.route.provider.id.as_str())
        && again == *input
}

fn original_holds<S: Services>(
    db: &Connection,
    reader: &str,
    book: &str,
    original: &Ticket<S>,
    chosen: bool,
) -> Result<()> {
    original.ensure_live(now())?;
    if let Some(account) = &original.account() {
        S::AiLedger::check(db, reader, book, &account.choice)?;
    }
    if !chosen || S::AiLedger::privacy(db, reader, book)?.1 {
        return Err(Error::Failure(STALE));
    }
    Ok(())
}

async fn compared<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    planned: &mut Planned<S>,
    original: Option<Arc<Ticket<S>>>,
    quote: bool,
) -> std::result::Result<(), Stop> {
    let route = planned.choice.as_ref().map(|c| Arc::clone(c.route()));
    let (r, b) = (reader.grant.id.clone(), book.to_owned());
    if let Some(first) = &original {
        let (first, chosen) = (Arc::clone(first), route.is_some());
        api.db(move |store| store.read(|db| original_holds::<S>(db, &r, &b, &first, chosen)))
            .await?;
    } else if api.config.intelligence.comparisons
        && input.mode != "quiz"
        && let Some(route) = &route
    {
        let private = api
            .db(move |store| store.read(|db| Ok(S::AiLedger::privacy(db, &r, &b)?.1)))
            .await?;
        let others = running::routes_for(api, &reader.grant.id).await?;
        planned.comparison_allowed = !private
            && others
                .iter()
                .any(|other| other.choice_id() != route.choice_id() && other.tasks().contains(&input.mode));
    }
    if quote
        && planned.dispatch
        && let (Some(first), Some(route)) = (&original, &route)
        && !route.free()
        && S::AiLedger::consent_required(route.id())
    {
        let (r, mode, provider) = (reader.grant.id.clone(), input.mode.clone(), route.id());
        let compares = first.request().operation_id.clone().unwrap_or_default();
        let since = now() - wordperch_intelligence_api::gate::DAY;
        let cost = api
            .db(move |store| store.read(|db| S::AiLedger::quote(db, &r, provider, &mode, since, &compares)))
            .await?;
        planned.cost = Some(cost);
    }
    planned.original = original;
    Ok(())
}

async fn grade<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    edition: &str,
    input: &StudyRequest,
    operations: &Operations<S>,
) -> std::result::Result<Planned<S>, Stop> {
    let (r, b, e, i) = (reader.clone(), book.to_owned(), edition.to_owned(), input.clone());
    let page = api
        .db(move |store| {
            store.write(|tx| {
                current::<S>(tx, &r, &b, &e)?;
                let state = S::AiStudyStore::load(tx, &r.grant.id, &b, &e)?;
                if state.active.is_none() && state.last_session.is_some() && i.session == state.last_session {
                    return Ok(StudyPage {
                        record: state.summary(),
                        message: Some("Quiz already completed.".into()),
                        ..StudyPage::of("progress")
                    });
                }
                let answered = state.answer(&i).map_err(Error::Failure)?;
                if !answered
                    .page
                    .authorized(&S::AiScope::read_scope::<Ports<S>>(tx, &r.grant.id, &e, &b)?)
                {
                    return Err(Error::Failure("invalid_question"));
                }
                S::AiStudyStore::save(tx, &r.grant.id, &b, &e, &answered.history)?;
                let next = &answered.history;
                if let Some(session) = &answered.page.session
                    && next.active.is_none()
                    && next.last_session.as_ref() == Some(session)
                {
                    S::AiStudyStore::quiz_completed::<Ports<S>>(tx, &r.grant.id, session, &b, &answered.page, now())?;
                }
                Ok(answered.page)
            })
        })
        .await?;
    let planned = immediate(operations, reader, book, edition, input, page);
    operations.finish_quiz(&reader.grant.id, book, edition, &planned.preview, now());
    Ok(planned)
}

async fn plan_page<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    (edition, original): (&str, Option<&Arc<Ticket<S>>>),
    input: &StudyRequest,
    history: StudyHistory,
    operations: &Operations<S>,
) -> std::result::Result<Planned<S>, Stop> {
    let (r, b, e) = (reader.clone(), book.to_owned(), edition.to_owned());
    let reading = api
        .db(move |store| {
            store.read(|db| {
                current::<S>(db, &r, &b, &e)?;
                S::AiScope::read_scope::<Ports<S>>(db, &r.grant.id, &e, &b)
            })
        })
        .await?;
    let quiz = input.mode == "quiz";
    if quiz
        && !input.restart
        && let Some(active) = history.active.as_ref().filter(|a| a.authorized(&reading))
    {
        let different = input.note_id.is_some() || input.chapter.is_some() && input.chapter != active.chapter;
        let page = StudyPage {
            mode: if different { "resume" } else { "quiz" }.into(),
            record: history.summary(),
            cached: true,
            ..active.clone()
        };
        return Ok(immediate(operations, reader, book, edition, input, page));
    }
    if input.resume_only {
        return Err(stale());
    }
    let sources = study_sources(&reading, &input.sources());
    let preview = build_study_page(
        input,
        reading.up_to,
        &sources,
        None,
        Progress::new(&history.summary(), history.record.complete),
        compose,
    );
    if let Some(original) = original {
        compares_with::<S>(original, input, &sources, reading.up_to, edition)?;
    }
    if sources.is_empty() {
        let (r, b, e) = (reader.clone(), book.to_owned(), edition.to_owned());
        let ahead = api
            .db(move |store| {
                store.read(|db| {
                    current::<S>(db, &r, &b, &e)?;
                    S::AiScope::behind::<Ports<S>>(db, &r.grant.id, &b)
                })
            })
            .await?;
        let page = if ahead {
            StudyPage {
                mode: "catchUp".into(),
                ..preview
            }
        } else {
            preview
        };
        return Ok(immediate(operations, reader, book, edition, input, page));
    }
    if wordperch_intelligence_api::rules::study::source_only_question(input, &sources).is_some() {
        return Ok(immediate(operations, reader, book, edition, input, preview));
    }
    let routes = running::routes(api).await?;
    let (r, b, mode, requested) = (
        reader.clone(),
        book.to_owned(),
        input.mode.clone(),
        input.choice.clone(),
    );
    let choice = api
        .db(move |store| {
            store.read(|db| {
                require_current::<S>(db, &r, now())?;
                S::AiModels::resolve(db, &r.grant.id, &b, &mode, requested.as_deref(), &routes)
            })
        })
        .await?;
    let read = Read {
        sources,
        history,
        up_to: reading.up_to,
    };
    Ok(sealed(
        operations,
        &api.study.cache,
        reader,
        (book, edition),
        input,
        preview,
        read,
        choice,
    ))
}

struct Read {
    sources: Vec<StudySource>,
    history: StudyHistory,
    up_to: Option<i32>,
}

#[expect(clippy::too_many_arguments, reason = "the key seals each of them")]
fn sealed<S: Services>(
    operations: &Operations<S>,
    cache: &Cache<S>,
    reader: &Reader,
    (book, edition): (&str, &str),
    input: &StudyRequest,
    preview: StudyPage,
    read: Read,
    choice: Option<Choice<S>>,
) -> Planned<S> {
    let Read {
        sources,
        history,
        up_to,
    } = read;
    let quiz = input.mode == "quiz";
    let bare = StudyRequest {
        operation_id: None,
        compare_to: None,
        ..input.clone()
    };
    let sources_json = serde_json::Value::Array(sources.iter().map(|s| s.wire(Mode::Lean)).collect()).to_string();
    let weak = if quiz {
        serde_json::to_string(&history.record.weak).unwrap_or_default()
    } else {
        String::new()
    };
    let reach = up_to.map_or_else(|| "null".to_owned(), |u| u.to_string());
    let profile = choice.as_ref().map_or_default(Choice::<S>::profile);
    let generation = choice.as_ref().map_or_default(|c| c.model().to_owned());
    let revisions = choice.as_ref().map_or_else(
        || ("null".to_owned(), "null".to_owned()),
        |c| (c.gate().preferences.to_string(), c.gate().book.to_string()),
    );
    let key = operations.seal(&[
        "study-v1",
        &reader.grant.id,
        book,
        edition,
        &profile,
        &generation,
        &revisions.0,
        &revisions.1,
        &reach,
        &encoded(&bare),
        &sources_json,
        &weak,
    ]);
    let revision = if quiz {
        history.revision.to_string()
    } else {
        String::new()
    };
    let proof = operations.seal(&[
        &key,
        &revision,
        input.operation_id.as_deref().unwrap_or_default(),
        input.compare_to.as_deref().unwrap_or_default(),
    ]);
    let cached = if choice.is_none() || input.restart {
        None
    } else {
        cache.get(&key)
    };
    let dispatch = cached.is_none() && choice.is_some();
    let first = if dispatch {
        StudyPage {
            preparing: true,
            questions: Vec::new(),
            ..preview.clone()
        }
    } else {
        preview.clone()
    };
    Planned {
        preview: first,
        edition: edition.to_owned(),
        proof,
        dispatch,
        choice,
        comparison_allowed: false,
        cost: None,
        original: None,
        work: Some(Work {
            input: input.clone(),
            sources,
            history,
            page: preview,
            up_to,
            key,
            cached,
        }),
    }
}

pub(super) async fn start<S: Services>(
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
                Progress::new(&summary, work.history.record.complete),
                compose,
            )
        },
    );
    let accepted = ready.blocks.iter().any(|b| b.ai) || ready.questions.iter().any(|q| q.ai);
    let page = StudyPage {
        cached: work.cached.is_some(),
        ..ready
    };
    if planned.choice.is_some() {
        with_book(api, reader, book).await?;
    }
    let fresh = planned.choice.is_some() && work.cached.is_none();
    let dispatched = check.ticket.as_ref().is_some_and(|t| t.dispatched());
    let history = work.history.clone();
    let published = api
        .db(move |store| {
            let commit = || {
                store.write(|tx| {
                    check.validate(tx, false)?;
                    commit::<S>(tx, &check, page.clone(), &history, |tx, reach| {
                        let (id, at) = (&check.reader.grant.id, now());
                        if dispatched && let Some(operation) = &check.input.operation_id {
                            S::AiLedger::settle(tx, id, operation, if accepted { "completed" } else { "sources" }, at)?;
                        }
                        if fresh {
                            let asked = match check.input.mode.as_str() {
                                "quiz" => "Quiz me",
                                "explain" => "Explain a highlight",
                                _ => "Recap my reading",
                            };
                            S::AiAsking::record_ask::<Ports<S>>(
                                tx,
                                id,
                                &check.book,
                                asked,
                                check.input.chapter.or(reach),
                                at,
                            )?;
                        }
                        Ok(())
                    })
                })
            };
            match &check.ticket {
                None => commit(),
                Some(ticket) => ticket.publish(now(), commit),
            }
        })
        .await?;
    if accepted && let Some(draft) = draft {
        api.study.cache.put(&work.key, &reader.grant.id, book, draft);
    }
    Ok(published)
}

async fn written<S: Services>(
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
        book: check.book.clone(),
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

async fn show<S: Services>(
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
        Progress::new(&summary, complete),
        compose,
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

fn commit<S: Services>(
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
                message: Some("Your quiz changed on another device.".into()),
                ..StudyPage::of("progress")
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

pub(super) async fn recheck<S: Services>(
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

fn rechecked<S: Services>(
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
        return if page.sources == study_sources(&reading, &ticket.request().sources()) {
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

pub(super) async fn execute<S: Services>(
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

pub(super) fn account_problem(code: &str) -> &'static str {
    match code {
        "ai_task_stopped" => "Stopped. Nothing more will be sent.",
        "openrouter_free_busy" => "Free models are busy right now. Try again shortly. Nothing was sent.",
        "openrouter_free_consent_required" => {
            "Accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter, or turn off Free models only. Nothing was sent."
        }
        "openrouter_spend_limits_required" => {
            "Set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter. With Free models only off, it can use paid models. Nothing was sent."
        }
        "intelligence_account_required" => {
            "The AI account you chose for this isn’t offered by your server any more. Choose another in Settings, under Intelligence. Nothing was sent."
        }
        "remote_provider_consent_required" => {
            "Allow your AI key in Settings, under Intelligence, before WordPerch sends it any text. Nothing was sent."
        }
        "openrouter_signed_out" => {
            "OpenRouter stopped accepting your key. Add a new one in Settings, under Intelligence. Nothing was sent."
        }
        "openrouter_credit" => {
            "Your OpenRouter key’s credit limit is used up, or too low for this. Raise it at openrouter.ai. Nothing was sent."
        }
        "openrouter_account" => {
            "OpenRouter won’t run this model with your key. Check<S> its privacy settings at openrouter.ai. Nothing was sent."
        }
        "openrouter_quota" => {
            "This could cost more than your limit for one request. You can raise it in Settings, under Intelligence. Nothing was sent."
        }
        "openrouter_unavailable" => "OpenRouter isn’t answering right now. Try again in a moment. Nothing was sent.",
        "openrouter_failed" | "openrouter_outcome_unknown" => {
            "OpenRouter couldn’t finish this answer. Check<S> Usage in Settings before trying again."
        }
        _ => "Your reading position changed. Reopen this review.",
    }
}

mod check;
mod compare;
mod page;
mod recheck;
mod run;

use crate::hosts::{Choice, Operations, Ticket};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::providers::routes::AccountRoute as _;
use wordperch_intelligence_api::study::operations::{Operations as _, Owner, STALE, Ticket as _};
use wordperch_intelligence_api::study::store::StoreCalls as _;
use wordperch_library_api::notes::Notes as _;

use rusqlite::Connection;
use wordperch_intelligence_api::rules::study::{StudyDraft, StudyHistory, StudyPage, StudyRequest, StudySource};
use wordperch_intelligence_api::tasks::wire::{Mode, Wire};

use wordperch_store::{Error, Result, now};

use super::{Api, Stop, stale};
use crate::api::book::{with_book, with_book_titled};
use crate::api::catalog::Reader;
use crate::api::running;
use crate::{Ports, Services};
use check::Check;
use page::plan_page;
pub(super) use recheck::{execute, recheck};
pub(super) use run::start;

pub(super) type Emit = tokio::sync::mpsc::UnboundedSender<StudyPage>;

#[derive(Clone, Copy)]
struct Studied<'a> {
    reader: &'a Reader,
    book: &'a str,
}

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
                    payer: declared.payer.to_string(),
                    label: declared.label.to_string(),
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
            let studied = Studied { reader, book };
            let mut planned =
                plan_page(api, studied, (&edition, original.as_ref()), input, history, operations).await?;
            compared(api, studied, input, &mut planned, original, quote).await?;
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
        S::AiLedger::check(db, reader, Some(book), &account.choice)?;
    }
    if !chosen || S::AiLedger::privacy(db, reader, Some(book))?.1 {
        return Err(Error::Failure(STALE));
    }
    Ok(())
}

async fn compared<S: Services>(
    api: &Arc<Api<S>>,
    studied: Studied<'_>,
    input: &StudyRequest,
    planned: &mut Planned<S>,
    original: Option<Arc<Ticket<S>>>,
    quote: bool,
) -> std::result::Result<(), Stop> {
    let Studied { reader, book } = studied;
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
            .db(move |store| store.read(|db| Ok(S::AiLedger::privacy(db, &r, Some(&b))?.1)))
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
        let (r, mode, provider) = (reader.grant.id.clone(), input.mode.clone(), route.id().to_owned());
        let compares = first.request().operation_id.clone().unwrap_or_default();
        let since = now() - wordperch_intelligence_api::gate::DAY;
        let cost = api
            .db(move |store| store.read(|db| S::AiLedger::quote(db, &r, &provider, &mode, since, &compares)))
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

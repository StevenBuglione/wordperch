//! `planStudy` and what runs a plan: `finish` (the reader's account asked, or a draft it wrote before, then the page
//! committed), `recheckStudy` and a ticket's `execute`. This server runs no model of its own: a page is the passages'
//! own unless the reader chose one of their accounts, which never falls back to the passages when it can't answer.
//! Comparing two models stays Kotlin's.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts::reader as accounts;
use wordperch_accounts::{Error, Result, now};
use wordperch_domain::intelligence::ask::study_sources;
use wordperch_domain::intelligence::study::{
    StudyDraft, StudyHistory, StudyPage, StudyRequest, StudySource, build_study_page,
};
use wordperch_intelligence::assistant::models::{self, Choice};
use wordperch_intelligence::assistant::{self as intelligence, read_scope};
use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::providers::task as gate_task;
use wordperch_intelligence::study::cache::Cache;
use wordperch_intelligence::study::operations::{self as operations, Operations, STALE, Ticket};
use wordperch_intelligence::study::{compose, model, store as kept};
use wordperch_intelligence::tasks::wire::{Mode, Wire};
use wordperch_library::notes;

use super::{Api, Stop, stale};
use crate::api::book::{with_book, with_book_titled};
use crate::api::catalog::Reader;
use crate::api::running;

/// Where a stream's partial pages go as the reader's account writes (`emit`).
pub(super) type Emit = tokio::sync::mpsc::UnboundedSender<StudyPage>;

/// What a request will answer with: Kotlin's `StudyPlan`.
pub(super) struct Planned {
    /// The first page: the preview, `preparing` while the reader's account writes.
    pub(super) preview: StudyPage,
    pub(super) edition: String,
    pub(super) proof: String,
    /// Whether running it sends the passages to the reader's account (no draft of theirs is kept for it).
    pub(super) dispatch: bool,
    /// The reader's account that writes it, or `None` for the passages alone.
    choice: Option<Choice>,
    /// The rest of `finish`, for a plan whose page is committed when it runs; `None` when the preview is the answer.
    work: Option<Work>,
    /// Whether the reader may compare this answer with a second model's (`allowComparison`).
    comparison_allowed: bool,
    /// What a comparison on the reader's own account may cost them, priced when it is prepared (#67).
    cost: Option<operations::StudyCost>,
    /// The first answer a comparison is made with (`original`).
    original: Option<Arc<Ticket>>,
}

/// What `finish` commits: the request, its passages and the quiz record it was planned from.
struct Work {
    input: StudyRequest,
    sources: Vec<StudySource>,
    history: StudyHistory,
    /// The page without a model's writing.
    page: StudyPage,
    /// How far the reader had read (`reading.upTo`).
    up_to: Option<i32>,
    /// What a draft is kept under (`studyCache`'s key).
    key: String,
    /// The draft the account wrote for this before, if it is still kept.
    cached: Option<StudyDraft>,
}

impl Planned {
    /// The plan as a ticket keeps it.
    pub(super) fn ticket(&self) -> operations::Plan {
        operations::Plan {
            preview: self.preview.clone(),
            edition: self.edition.clone(),
            proof: self.proof.clone(),
            account: self.choice.as_ref().map(|c| {
                let declared = c.route.declaration();
                operations::Account {
                    choice: c.gate.clone(),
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

/// `validate(db, ticket)`: what a plan's page is checked against before the account is asked and when it is kept.
#[derive(Clone)]
struct Check {
    reader: Reader,
    book: String,
    edition: String,
    input: StudyRequest,
    sources: Vec<StudySource>,
    up_to: Option<i32>,
    revision: i32,
    choice: Option<gate::Choice>,
    ticket: Option<Arc<Ticket>>,
    original: Option<Arc<Ticket>>,
}

impl Check {
    /// Still signed in the same way and reading the same edition, the choice still standing, the passages still those
    /// read, and a ticket's quiz not moved on. `live` checks the ticket too (its `publish` does when it keeps a page).
    fn validate(&self, db: &Connection, live: bool) -> Result<()> {
        if let Some(original) = &self.original {
            original_holds(db, &self.reader.grant.id, &self.book, original, self.choice.is_some())?;
        }
        if live && let Some(ticket) = &self.ticket {
            ticket.ensure_live(now())?;
        }
        let id = &self.reader.grant.id;
        current(db, &self.reader, &self.book, &self.edition)?;
        if let Some(choice) = &self.choice {
            gate::check(db, id, &self.book, choice)?;
        }
        let reading = read_scope(db, id, &self.edition, &self.book)?;
        if reading.up_to != self.up_to || study_sources(&reading, &self.input.sources()) != self.sources {
            return Err(Error::Failure("invalid_question"));
        }
        if self.ticket.is_some()
            && self.input.mode == "quiz"
            && kept::load(db, id, &self.book, &self.edition)?.revision != self.revision
        {
            return Err(Error::Failure(STALE));
        }
        Ok(())
    }
}

/// The reader's library as the gate checks it for a study run: the book opened again, and [`Check::validate`].
struct Studying {
    api: Arc<Api>,
    check: Check,
}

impl gate::Library for Studying {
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

/// `planStudy`'s checks of the request itself.
fn check(input: &StudyRequest) -> std::result::Result<(), Stop> {
    let len = |s: &str| wordperch_domain::kotlin::utf16_len(s);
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
        || input.person.as_deref().is_some_and(|p| {
            wordperch_domain::kotlin::is_blank(p) || len(p) > 64 || p != wordperch_domain::kotlin::trim(p)
        });
    if resume || shape || recap {
        Err(invalid())
    } else {
        Ok(())
    }
}

/// `lenses`' names.
const LENSES: [&str; 7] = ["meaning", "simple", "context", "people", "reason", "analogy", "terms"];

/// `stillCurrent`, or `sign_in_required`.
pub(super) fn require_current(db: &Connection, reader: &Reader, now: i64) -> Result<()> {
    if accounts::still_current(db, &reader.grant, &reader.connection, now)? {
        Ok(())
    } else {
        Err(Error::Failure("sign_in_required"))
    }
}

/// `current(db)`: still signed in the same way, and still reading `edition`.
fn current(db: &Connection, reader: &Reader, book: &str, edition: &str) -> Result<()> {
    require_current(db, reader, now())?;
    if notes::edition_for(db, &reader.grant.id, book)?.as_deref() == Some(edition) {
        Ok(())
    } else {
        Err(Error::Failure("sign_in_required"))
    }
}

fn encoded(value: &impl Wire) -> String {
    value.wire(Mode::Lean).to_string()
}

/// `immediate(page)`: a page that is the answer as it is, sealed with what it was made from.
fn immediate(
    operations: &Operations,
    reader: &Reader,
    book: &str,
    edition: &str,
    input: &StudyRequest,
    page: StudyPage,
) -> Planned {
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

/// `planStudy`: the page the request answers with, or what it is refused with.
pub(super) async fn plan(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    operations: &Operations,
    quote: bool,
) -> std::result::Result<Planned, Stop> {
    check(input)?;
    with_book(api, reader, book).await?;
    // Only an explicit, second model may reuse a completed answer's scope; the answer itself is never sent again.
    let original = match &input.compare_to {
        Some(anchor) => Some(original(api, reader, book, input, anchor, operations)?),
        None => None,
    };
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    let existing = api
        .db(move |store| store.read(|db| Ok(notes::edition_for(db, &p, &b)?)))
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
                current(db, &r, &b, &e)?;
                kept::load(db, &r.grant.id, &b, &e)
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

/// `planStudy`'s `original`: the first answer `anchor` names, which a second model of the reader's may answer again
/// when Study's comparisons are allowed (`WORDPERCH_MODEL_COMPARISON`); otherwise the request is stale.
fn original(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    anchor: &str,
    operations: &Operations,
) -> std::result::Result<Arc<Ticket>, Stop> {
    let route = input
        .choice
        .as_deref()
        .is_some_and(|c| c.starts_with("local:") || c.starts_with("account:"));
    if !api.config.intelligence.comparisons
        || !["explain", "recap"].contains(&input.mode.as_str())
        || !wordperch_domain::reading::shared::is_uuid(anchor)
        || !route
        || input.operation_id.as_deref() == Some(anchor)
    {
        return Err(stale());
    }
    let session = operations.session(&reader.grant.id, reader.grant.display, &reader.grant.session()?);
    let first = operations
        .lookup(&reader.grant.id, &session, anchor, Some(book), None, now())?
        .ok_or_else(stale)?;
    if comparable(&first, input, anchor) {
        Ok(first)
    } else {
        Err(stale())
    }
}

/// Whether `input` asks `first`'s question again of a second model: the first allowed it, was answered by a model,
/// and the request is the same but for the model, its operation and the answer it compares with.
pub(super) fn comparable(first: &Ticket, input: &StudyRequest, anchor: &str) -> bool {
    let Some(account) = &first.account else {
        return false;
    };
    let again = StudyRequest {
        choice: input.choice.clone(),
        operation_id: input.operation_id.clone(),
        compare_to: Some(anchor.to_owned()),
        ..first.request.clone()
    };
    first.comparison_allowed
        && input.choice.as_deref() != Some(account.choice.route.provider.id.as_str())
        && again == *input
}

/// `checkOriginal`: the first answer's ticket still live, its account's choice still standing, and a model of the
/// reader's answering again about a book not private from AI.
fn original_holds(db: &Connection, reader: &str, book: &str, original: &Ticket, chosen: bool) -> Result<()> {
    original.ensure_live(now())?;
    if let Some(account) = &original.account {
        gate::check(db, reader, book, &account.choice)?;
    }
    if !chosen || gate::privacy(db, reader, book)?.1 {
        return Err(Error::Failure(STALE));
    }
    Ok(())
}

/// `allowComparison` and the comparison's `cost`: a first answer may be compared when another of the reader's
/// accounts takes the task and the book isn't private; a comparison on a paid account is priced as it is prepared.
async fn compared(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    planned: &mut Planned,
    original: Option<Arc<Ticket>>,
    quote: bool,
) -> std::result::Result<(), Stop> {
    let route = planned.choice.as_ref().map(|c| Arc::clone(&c.route));
    let (r, b) = (reader.grant.id.clone(), book.to_owned());
    if let Some(first) = &original {
        let (first, chosen) = (Arc::clone(first), route.is_some());
        api.db(move |store| store.read(|db| original_holds(db, &r, &b, &first, chosen)))
            .await?;
    } else if api.config.intelligence.comparisons
        && input.mode != "quiz"
        && let Some(route) = &route
    {
        let private = api
            .db(move |store| store.read(|db| Ok(gate::privacy(db, &r, &b)?.1)))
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
        && gate::consent_required(route.id())
    {
        let (r, mode, provider) = (reader.grant.id.clone(), input.mode.clone(), route.id());
        let compares = first.request.operation_id.clone().unwrap_or_default();
        let since = now() - gate::DAY;
        let cost = api
            .db(move |store| store.read(|db| gate::quote(db, &r, provider, &mode, since, &compares)))
            .await?;
        planned.cost = Some(cost);
    }
    planned.original = original;
    Ok(())
}

/// `planStudy`'s `grade`: the answer graded and kept; the last one completes the quiz (#108).
async fn grade(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    edition: &str,
    input: &StudyRequest,
    operations: &Operations,
) -> std::result::Result<Planned, Stop> {
    let (r, b, e, i) = (reader.clone(), book.to_owned(), edition.to_owned(), input.clone());
    let page = api
        .db(move |store| {
            store.write(|tx| {
                current(tx, &r, &b, &e)?;
                let state = kept::load(tx, &r.grant.id, &b, &e)?;
                if state.active.is_none() && state.last_session.is_some() && i.session == state.last_session {
                    return Ok(StudyPage {
                        record: state.summary(),
                        message: Some("Quiz already completed.".into()),
                        ..StudyPage::of("progress")
                    });
                }
                let answered = state.answer(&i).map_err(Error::Failure)?;
                if !answered.page.authorized(&read_scope(tx, &r.grant.id, &e, &b)?) {
                    return Err(Error::Failure("invalid_question"));
                }
                kept::save(tx, &r.grant.id, &b, &e, &answered.history)?;
                let next = &answered.history;
                if let Some(session) = &answered.page.session
                    && next.active.is_none()
                    && next.last_session.as_ref() == Some(session)
                {
                    kept::quiz_completed(tx, &r.grant.id, session, &b, &answered.page, now())?;
                }
                Ok(answered.page)
            })
        })
        .await?;
    let planned = immediate(operations, reader, book, edition, input, page);
    operations.finish_quiz(&reader.grant.id, book, edition, &planned.preview, now());
    Ok(planned)
}

/// `planStudy` for a recap, quiz or Explain: the round in progress, a page to catch up, or the passages' page.
async fn plan_page(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    (edition, original): (&str, Option<&Arc<Ticket>>),
    input: &StudyRequest,
    history: StudyHistory,
    operations: &Operations,
) -> std::result::Result<Planned, Stop> {
    let (r, b, e) = (reader.clone(), book.to_owned(), edition.to_owned());
    let reading = api
        .db(move |store| {
            store.read(|db| {
                current(db, &r, &b, &e)?;
                read_scope(db, &r.grant.id, &e, &b)
            })
        })
        .await?;
    let quiz = input.mode == "quiz";
    if quiz
        && !input.restart
        && let Some(active) = history.active.as_ref().filter(|a| a.authorized(&reading))
    {
        // One active quiz per edition. Never replace a different scope without a choice.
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
        &history.summary(),
        history.record.complete,
        compose,
    );
    if let Some(original) = original {
        compares_with(original, input, &sources, reading.up_to, edition)?;
    }
    if sources.is_empty() {
        let (r, b, e) = (reader.clone(), book.to_owned(), edition.to_owned());
        let ahead = api
            .db(move |store| {
                store.read(|db| {
                    current(db, &r, &b, &e)?;
                    intelligence::behind(db, &r.grant.id, &b)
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
    if wordperch_domain::intelligence::study::source_only_question(input, &sources).is_some() {
        return Ok(immediate(operations, reader, book, edition, input, preview));
    }
    // `modelChoice`: the reader's account for the task, or the passages alone.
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
                require_current(db, &r, now())?;
                models::resolve(db, &r.grant.id, &b, &mode, requested.as_deref(), &routes)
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

/// A comparison's first answer: a model wrote it, over the same passages, read as far, in the same edition.
fn compares_with(
    original: &Ticket,
    input: &StudyRequest,
    sources: &[StudySource],
    up_to: Option<i32>,
    edition: &str,
) -> std::result::Result<(), Stop> {
    let prior = original.completed(now())?;
    if !prior.blocks.iter().any(|b| b.ai)
        || prior.sources != sources
        || prior.up_to != up_to
        || original.edition != edition
        || sources.is_empty()
        || wordperch_domain::intelligence::study::source_only_question(input, sources).is_some()
    {
        return Err(stale());
    }
    Ok(())
}

/// What the reader had read when a page was planned.
struct Read {
    sources: Vec<StudySource>,
    history: StudyHistory,
    up_to: Option<i32>,
}

/// The plan `finish` completes, sealed with everything it was made from (`key`, then `proof`), and the draft the
/// reader's account wrote for exactly that before, if it is kept.
#[allow(clippy::too_many_arguments, reason = "Kotlin's key seals each of them")]
fn sealed(
    operations: &Operations,
    cache: &Cache,
    reader: &Reader,
    (book, edition): (&str, &str),
    input: &StudyRequest,
    preview: StudyPage,
    read: Read,
    choice: Option<Choice>,
) -> Planned {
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
    let profile = choice.as_ref().map_or_default(Choice::profile);
    let generation = choice.as_ref().map_or_default(|c| c.model().to_owned());
    let revisions = choice.as_ref().map_or_else(
        || ("null".to_owned(), "null".to_owned()),
        |c| (c.gate.preferences.to_string(), c.gate.book.to_string()),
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

/// `plan.start(ticket)`'s `finish`: the preview, or the page the reader's account wrote (or wrote before), committed.
pub(super) async fn start(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    planned: &Planned,
    ticket: Option<Arc<Ticket>>,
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
        choice: planned.choice.as_ref().map(|c| c.gate.clone()),
        ticket,
        original: planned.original.clone(),
    };
    let draft = match (&work.cached, &planned.choice) {
        (Some(cached), _) => Some(cached.clone()),
        // A reader's own account never falls back to the passages alone: they see why it didn't run (#191).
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
                &summary,
                work.history.record.complete,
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
    // Read before `publish` takes the ticket's lock, which its commit runs under.
    let dispatched = check.ticket.as_ref().is_some_and(|t| t.dispatched());
    let history = work.history.clone();
    let published = api
        .db(move |store| {
            // A ticket's `publish` checks it is still live, under its lock, before committing.
            let commit = || {
                store.write(|tx| {
                    check.validate(tx, false)?;
                    commit(tx, &check, page.clone(), &history, |tx, reach| {
                        let (id, at) = (&check.reader.grant.id, now());
                        if dispatched && let Some(operation) = &check.input.operation_id {
                            gate::settle(tx, id, operation, if accepted { "completed" } else { "sources" }, at)?;
                        }
                        if fresh {
                            let asked = match check.input.mode.as_str() {
                                "quiz" => "Quiz me",
                                "explain" => "Explain a highlight",
                                _ => "Recap my reading",
                            };
                            intelligence::record_ask(tx, id, &check.book, asked, check.input.chapter.or(reach), at)?;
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

/// `ContractTasks.study` run on the reader's account, as one task through the gate.
/// With `emit`, each grounded partial set the account reports (`progress`) is shown as it arrives, as Kotlin's `finish`
/// does, while the set is still being written.
async fn written(
    api: &Arc<Api>,
    check: &Check,
    work: &Work,
    choice: &Choice,
    emit: Option<&Emit>,
) -> std::result::Result<StudyDraft, Stop> {
    let tasks = running::tasks(api)?;
    let library = Studying {
        api: api.clone(),
        check: check.clone(),
    };
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &library,
        runs: running::RUNS,
    };
    let reader = &check.reader.grant.id;
    let mut task = model::task_request(reader, &work.input, &work.sources, &work.history.record.weak);
    let call = gate::Call {
        reader: reader.clone(),
        book: check.book.clone(),
        task: work.input.mode.clone(),
        choice: choice.gate.clone(),
        operation: work.input.operation_id.clone(),
        title: None,
        // A comparison names the answer it is compared with, and goes only once a paid one's cost is confirmed.
        compares: check.ticket.as_ref().and_then(|t| {
            let ticket = gate::Ticket {
                needs_confirmation: t.needs_confirmation(),
                confirmed: t.confirmed(),
            };
            t.request.compare_to.clone().map(|id| (id, ticket))
        }),
        // A ticket's receipt stays open until its page is kept (`start`) or its run fails (`execute`).
        study: check.ticket.clone(),
    };
    let Some(emit) = emit else {
        return Ok(model::written(&gated, choice.route.as_ref(), call, task).await?);
    };
    let (sender, mut partials) = tokio::sync::mpsc::unbounded_channel();
    let grounding = task.clone();
    task.progress = Some(Arc::new(move |draft: &gate_task::Draft| {
        if let Some(partial) = model::partial(&grounding, draft) {
            let _ = sender.send(partial);
        }
    }));
    let mut run = Box::pin(model::written(&gated, choice.route.as_ref(), call, task));
    let mut shown = 0;
    loop {
        tokio::select! {
            biased;
            Some(partial) = partials.recv() => shown = show(api, check, work, &partial, shown, emit).await?,
            written = &mut run => {
                // What the account reported before it finished is shown first, as it was as it arrived in Kotlin.
                while let Ok(partial) = partials.try_recv() {
                    shown = show(api, check, work, &partial, shown, emit).await?;
                }
                return Ok(written?);
            }
        }
    }
}

/// `finish`'s `onItems`: a partial set, shown (`preparing`) once it adds a model's block, after the book, the request
/// and the ticket are checked again and the page against what the reader may read; the blocks shown so far.
async fn show(
    api: &Arc<Api>,
    check: &Check,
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
        &summary,
        complete,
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
            let reading = read_scope(db, &checked.reader.grant.id, &checked.edition, &checked.book)?;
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
    let _ = emit.send(StudyPage {
        preparing: true,
        ..frame
    });
    Ok(count)
}

/// `finish`'s `commit`: the page checked against what the reader may read now, then `kept` (the receipt and the Ask
/// history, given how far the reader had read); a quiz's new round kept, unless another device moved the quiz on.
fn commit(
    tx: &Connection,
    check: &Check,
    page: StudyPage,
    history: &StudyHistory,
    kept: impl FnOnce(&Connection, Option<i32>) -> Result<()>,
) -> Result<StudyPage> {
    let (reader, book, edition, input) = (&check.reader.grant.id, &check.book, &check.edition, &check.input);
    let now_reading = read_scope(tx, reader, edition, book)?;
    if !page.authorized(&now_reading)
        || input.note_id.is_some() && study_sources(&now_reading, &input.sources()) != check.sources
    {
        return Err(Error::Failure("invalid_question"));
    }
    kept(tx, check.up_to)?;
    if input.mode != "quiz" || page.questions.is_empty() {
        return Ok(page);
    }
    let latest = kept::load(tx, reader, book, edition)?;
    // A slower generation must never overwrite a newer answer or session.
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
        session: Some(wordperch_accounts::uuid()?),
        record: latest.record.clone(),
        ..page
    };
    let next = StudyHistory {
        active: Some(fresh.clone()),
        revision: latest.revision + 1,
        ..latest
    };
    kept::save(tx, reader, book, edition, &next)?;
    Ok(fresh)
}

/// `recheckStudy`: a finished page, still what the reader may read; with `review`, a quiz's round as it stands now.
pub(super) async fn recheck(
    api: &Arc<Api>,
    reader: &Reader,
    ticket: &Arc<Ticket>,
    page: StudyPage,
    review: bool,
) -> std::result::Result<StudyPage, Stop> {
    let book = ticket.book.clone();
    with_book(api, reader, &book).await?;
    let (r, t) = (reader.clone(), ticket.clone());
    Ok(api
        .db(move |store| store.read(|db| rechecked(db, &r, &t, page, review)))
        .await?)
}

fn rechecked(db: &Connection, reader: &Reader, ticket: &Ticket, page: StudyPage, review: bool) -> Result<StudyPage> {
    let stale = || Error::Failure(STALE);
    let (id, book) = (&reader.grant.id, &ticket.book);
    require_current(db, reader, now())?;
    if notes::edition_for(db, id, book)?.as_deref() != Some(ticket.edition.as_str()) {
        return Err(stale());
    }
    let reading = read_scope(db, id, &ticket.edition, book)?;
    if !page.authorized(&reading) || page.session.is_none() && page.up_to != reading.up_to {
        return Err(stale());
    }
    if page.session.is_none() {
        return if page.sources == study_sources(&reading, &ticket.request.sources()) {
            Ok(page)
        } else {
            Err(stale())
        };
    }
    let history = kept::load(db, id, book, &ticket.edition)?;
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

/// `ticket.execute(plan, …)`: the one request that runs the ticket commits its page; any other waits
/// for that page and checks it again for itself.
pub(super) async fn execute(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    ticket: Arc<Ticket>,
    planned: Planned,
    emit: &Emit,
) -> std::result::Result<StudyPage, Stop> {
    if !ticket.acquire(&planned.proof, planned.dispatch, now())? {
        let page = ticket.wait().await?;
        let page = recheck(api, reader, &ticket, page, false).await?;
        ticket.ensure_live(now())?;
        return Ok(page);
    }
    let ran = async {
        let page = start(api, reader, book, &planned, Some(ticket.clone()), Some(emit)).await?;
        if !ticket.finished() {
            let page = recheck(api, reader, &ticket, page, false).await?;
            return Ok(ticket.publish(now(), || Ok(page))?);
        }
        Ok(page)
    }
    .await;
    if let Err(stop) = &ran {
        let stopped = matches!(stop, Stop::Fail(Error::Failure(code)) if *code == wordperch_intelligence::tasks::problems::STOPPED);
        let state = ticket.fail(stopped);
        // `onFailure`: a receipt written for this run ends as the ticket did, unless the provider already ended it.
        if state != "completed"
            && ticket.dispatched()
            && let Some(operation) = ticket.request.operation_id.clone()
        {
            let reader = reader.grant.id.clone();
            let _ = api
                .db(move |store| store.write(|tx| gate::settle(tx, &reader, &operation, state, now())))
                .await;
        }
    }
    ran
}

/// `accountProblem`: what a reader is told when the AI account chosen for a task can't answer (#207), else that their
/// reading moved on.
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
            "OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai. Nothing was sent."
        }
        "openrouter_quota" => {
            "This could cost more than your limit for one request. You can raise it in Settings, under Intelligence. Nothing was sent."
        }
        "openrouter_unavailable" => "OpenRouter isn’t answering right now. Try again in a moment. Nothing was sent.",
        "openrouter_failed" | "openrouter_outcome_unknown" => {
            "OpenRouter couldn’t finish this answer. Check Usage in Settings before trying again."
        }
        _ => "Your reading position changed. Reopen this review.",
    }
}

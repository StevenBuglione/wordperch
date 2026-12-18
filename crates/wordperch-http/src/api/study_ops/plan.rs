//! `planStudy` where no model answers, and what runs a plan: `finish`'s commit, `recheckStudy` and a ticket's
//! `execute`. With no model there is no draft, no cached draft and nothing to compare: every page is the passages'
//! own, and only a quiz keeps anything (its round, in `reader_study`).

use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts::reader as accounts;
use wordperch_accounts::{Error, Result, now};
use wordperch_domain::intelligence::ask::study_sources;
use wordperch_domain::intelligence::study::{StudyHistory, StudyPage, StudyRequest, StudySource, build_study_page};
use wordperch_intelligence::assistant::{self as intelligence, read_scope};
use wordperch_intelligence::study::operations::{self as operations, Operations, STALE, Ticket};
use wordperch_intelligence::study::{compose, store as kept};
use wordperch_intelligence::tasks::wire::{Mode, Wire};
use wordperch_library::notes;

use super::{Api, Stop, stale};
use crate::api::book::with_book;
use crate::api::catalog::Reader;

/// What a request will answer with: Kotlin's `StudyPlan` without a model.
pub(super) struct Planned {
    pub(super) preview: StudyPage,
    pub(super) edition: String,
    pub(super) proof: String,
    /// The rest of `finish`, for a plan whose page is committed when it runs; `None` when the preview is the answer.
    work: Option<Work>,
}

/// What `finish` commits: the request, its passages and the quiz record it was planned from.
struct Work {
    input: StudyRequest,
    sources: Vec<StudySource>,
    history: StudyHistory,
}

impl Planned {
    /// The plan as a ticket keeps it.
    pub(super) fn ticket(&self) -> operations::Plan {
        operations::Plan {
            preview: self.preview.clone(),
            edition: self.edition.clone(),
            proof: self.proof.clone(),
            account: None,
            dispatch: false,
            comparison_allowed: false,
            cost: None,
        }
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
        work: None,
    }
}

/// `planStudy` with no model: the page the request answers with, or what it is refused with.
pub(super) async fn plan(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    input: &StudyRequest,
    operations: &Operations,
) -> std::result::Result<Planned, Stop> {
    check(input)?;
    with_book(api, reader, book).await?;
    if input.compare_to.is_some() {
        // A comparison needs a first answer a model wrote, and a second model.
        return Err(stale());
    }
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
            work: None,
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
        _ => plan_page(api, reader, book, &edition, input, history, operations).await,
    }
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
    edition: &str,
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
    let (r, mode, choice) = (reader.clone(), input.mode.clone(), input.choice.clone());
    api.db(move |store| {
        store.read(|db| {
            require_current(db, &r, now())?;
            intelligence::no_model(db, &r.grant.id, &mode, choice.as_deref())
        })
    })
    .await?;
    Ok(sealed(
        operations, reader, book, edition, input, preview, sources, history,
    ))
}

/// The plan `finish` completes, sealed with everything it was made from (`key`, then `proof`).
#[allow(clippy::too_many_arguments, reason = "Kotlin's key seals each of them")]
fn sealed(
    operations: &Operations,
    reader: &Reader,
    book: &str,
    edition: &str,
    input: &StudyRequest,
    preview: StudyPage,
    sources: Vec<StudySource>,
    history: StudyHistory,
) -> Planned {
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
    let up_to = preview.up_to.map_or_else(|| "null".to_owned(), |u| u.to_string());
    let key = operations.seal(&[
        "study-v1",
        &reader.grant.id,
        book,
        edition,
        "",
        "",
        "null",
        "null",
        &up_to,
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
    Planned {
        preview,
        edition: edition.to_owned(),
        proof,
        work: Some(Work {
            input: input.clone(),
            sources,
            history,
        }),
    }
}

/// `plan.start(ticket)` with no model: the preview, or `finish`'s committed page.
pub(super) async fn start(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    planned: &Planned,
    ticket: Option<Arc<Ticket>>,
) -> std::result::Result<StudyPage, Stop> {
    let Some(work) = &planned.work else {
        return Ok(planned.preview.clone());
    };
    let (r, b, e) = (reader.clone(), book.to_owned(), planned.edition.clone());
    let (page, input, sources, history) = (
        planned.preview.clone(),
        work.input.clone(),
        work.sources.clone(),
        work.history.clone(),
    );
    Ok(api
        .db(move |store| {
            // A ticket's `publish` checks it is still live, under its lock, before committing.
            let commit = || {
                store.write(|tx| {
                    current(tx, &r, &b, &e)?;
                    commit(tx, &r.grant.id, &b, &e, page.clone(), &input, &sources, &history)
                })
            };
            match &ticket {
                None => commit(),
                Some(ticket) => ticket.publish(now(), commit),
            }
        })
        .await?)
}

/// `finish`'s `commit`: the page checked against what the reader may read now; a quiz's new round kept, unless
/// another device moved the quiz on meanwhile.
#[allow(clippy::too_many_arguments, reason = "the plan's parts, each checked")]
fn commit(
    tx: &Connection,
    reader: &str,
    book: &str,
    edition: &str,
    page: StudyPage,
    input: &StudyRequest,
    sources: &[StudySource],
    history: &StudyHistory,
) -> Result<StudyPage> {
    let now_reading = read_scope(tx, reader, edition, book)?;
    if !page.authorized(&now_reading)
        || input.note_id.is_some() && study_sources(&now_reading, &input.sources()) != sources
    {
        return Err(Error::Failure("invalid_question"));
    }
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

/// `ticket.execute(plan, …)` with no model: the one request that runs the ticket commits its page; any other waits
/// for that page and checks it again for itself.
pub(super) async fn execute(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    ticket: Arc<Ticket>,
    planned: Planned,
) -> std::result::Result<StudyPage, Stop> {
    if !ticket.acquire(&planned.proof, false, now())? {
        let page = ticket.wait().await?;
        let page = recheck(api, reader, &ticket, page, false).await?;
        ticket.ensure_live(now())?;
        return Ok(page);
    }
    let ran = async {
        let page = start(api, reader, book, &planned, Some(ticket.clone())).await?;
        if !ticket.finished() {
            let page = recheck(api, reader, &ticket, page, false).await?;
            return Ok(ticket.publish(now(), || Ok(page))?);
        }
        Ok(page)
    }
    .await;
    if ran.is_err() {
        ticket.fail(false);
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

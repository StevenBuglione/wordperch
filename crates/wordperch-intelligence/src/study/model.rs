//! A study's model step (Kotlin `ContractTasks.study` run through `runLocal`): the recap, quiz or lens over the
//! sources as a study set, sent through the model-call gate and grounded in the passages before the page's own
//! checks see it.
//!
//! A reader's account answers through [`gate::run_task`] and hands back a grounded study set ([`written`]). A plain
//! provider's reply through [`gate::run_local`] is text, read here with OpenRouter's study-set format ([`draft`]).

use std::sync::Arc;

use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::ask::StudySource;
use wordperch_domain::intelligence::study::{StudyDraft, StudyLine, StudyRequest};

use crate::gate::{self, Account, Call, Gated, Library, Provider, Request};
use crate::providers::formats::RouterFormat;
use crate::providers::task::{self, Draft, StudyItem, StudySpec, TaskRequest};
use crate::tasks::store::{Handle, Tasks};

/// What Study reports when its model can't answer (`"local_provider_unavailable"`).
pub const UNAVAILABLE: &str = "local_provider_unavailable";

/// The provider task for a study request: the sources' quotes in order, and what to write over them.
pub fn task_request(reader: &str, request: &StudyRequest, sources: &[StudySource], weak: &[String]) -> TaskRequest {
    let mut task = TaskRequest::new(reader, &request.mode, sources.iter().map(|s| s.quote.clone()).collect());
    task.study = Some(StudySpec {
        mode: request.mode.clone(),
        count: request.count.clamp(1, 12),
        lens: Some(request.lens.clone()),
        depth: Some(request.depth.clone()),
        focus: weak.to_vec(),
    });
    task
}

/// `studyDraft(Grounding.check(task, draft))`: the reply as a grounded study set, or [`UNAVAILABLE`].
pub fn study_draft(task: &TaskRequest, text: &str) -> Result<StudyDraft> {
    let draft = RouterFormat::of(task)
        .and_then(|format| format.draft(text, ""))
        .ok_or(Error::Failure(UNAVAILABLE))?;
    match task::check(task, draft) {
        Ok(Draft::StudySet(items)) => Ok(lines(items)),
        _ => Err(Error::Failure(UNAVAILABLE)),
    }
}

/// `progress`'s partial set, grounded as the whole one is (`Grounding.check(task, partial) as? Draft.StudySet`), or
/// `None` when it isn't a grounded study set yet.
pub fn partial(task: &TaskRequest, draft: &Draft) -> Option<StudyDraft> {
    match task::check(task, draft.clone()) {
        Ok(Draft::StudySet(items)) => Some(lines(items)),
        _ => None,
    }
}

/// `studyDraft(set)`.
fn lines(items: Vec<StudyItem>) -> StudyDraft {
    StudyDraft {
        items: items
            .into_iter()
            .map(|item| StudyLine {
                source: usize::try_from(item.passage).unwrap_or(usize::MAX),
                component: item.kind,
                point: item.point,
                prompt: item.prompt,
                answer: item.quote,
            })
            .collect(),
    }
}

/// `ContractTasks.study` on the reader's own `account`, as one task through the gate: its grounded study set, or
/// [`UNAVAILABLE`] for any other draft.
pub async fn written(gated: &Gated<'_>, account: &dyn Account, call: Call, task: TaskRequest) -> Result<StudyDraft> {
    match gate::run_task(gated, account, call, task, false).await?.draft {
        Draft::StudySet(items) => Ok(lines(items)),
        _ => Err(Error::Failure(UNAVAILABLE)),
    }
}

/// The study set for `request`, written by the reader's chosen model through the gate.
pub async fn draft(
    tasks: &Arc<Tasks>,
    current: Option<&Arc<Handle>>,
    library: &dyn Library,
    provider: &dyn Provider,
    call: Call,
    task: &TaskRequest,
    runs: bool,
) -> Result<StudyDraft> {
    let request = Request {
        passages: i32::try_from(task.passages.len()).unwrap_or(i32::MAX),
        model: call.choice.model.clone(),
    };
    let reply = gate::run_local(tasks, current, library, provider, call, request, runs).await?;
    study_draft(task, &reply.text)
}

//! A study's model step (Kotlin `ContractTasks.study` run through `runLocal`): the recap, quiz or lens over the
//! sources as a study set, sent through the model-call gate and grounded in the passages before the page's own
//! checks see it.
//!
//! The gate returns the model's reply as text; until it hands back drafts (the models lane connects `run_local` to
//! `ReaderProviders::run`), the text is read here with OpenRouter's study-set format, as a provider's reply would be.

use std::sync::Arc;

use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::ask::StudySource;
use wordperch_domain::intelligence::study::{StudyDraft, StudyLine, StudyRequest};

use crate::gate::{self, Call, Library, Provider, Request};
use crate::providers::formats::RouterFormat;
use crate::providers::task::{self, Draft, StudySpec, TaskRequest};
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
        Ok(Draft::StudySet(items)) => Ok(StudyDraft {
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
        }),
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

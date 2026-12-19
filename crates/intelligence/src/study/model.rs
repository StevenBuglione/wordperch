use std::sync::Arc;

use crate::rules::ask::StudySource;
use crate::rules::study::{StudyDraft, StudyLine, StudyRequest};
use wordperch_store::{Error, Result};

use crate::gate::{self, Account, Call, Gated, Library, Provider, Request};
use crate::providers::formats::RouterFormat;
use crate::providers::task::{self, Draft, StudyItem, StudySpec, TaskRequest};
use crate::tasks::store::{Handle, Tasks};

pub const UNAVAILABLE: &str = "local_provider_unavailable";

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

pub fn study_draft(task: &TaskRequest, text: &str) -> Result<StudyDraft> {
    let draft = RouterFormat::of(task)
        .and_then(|format| format.draft(text, ""))
        .ok_or(Error::Failure(UNAVAILABLE))?;
    match task::check(task, draft) {
        Ok(Draft::StudySet(items)) => Ok(lines(items)),
        _ => Err(Error::Failure(UNAVAILABLE)),
    }
}

pub fn partial(task: &TaskRequest, draft: &Draft) -> Option<StudyDraft> {
    match task::check(task, draft.clone()) {
        Ok(Draft::StudySet(items)) => Some(lines(items)),
        _ => None,
    }
}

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

pub async fn written<C: crate::Config>(
    gated: &Gated<'_>,
    account: &dyn Account,
    call: Call,
    task: TaskRequest,
) -> Result<StudyDraft> {
    match gate::run_task::<C>(gated, account, call, task, false).await?.draft {
        Draft::StudySet(items) => Ok(lines(items)),
        _ => Err(Error::Failure(UNAVAILABLE)),
    }
}

pub async fn draft<C: crate::Config>(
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
    let reply = gate::run_local::<C>(tasks, current, library, provider, call, request, runs).await?;
    study_draft(task, &reply.text)
}

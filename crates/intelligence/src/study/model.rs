use std::sync::Arc;

use crate::rules::ask::StudySource;
use crate::rules::study::{StudyDraft, StudyLine, StudyRequest};
use wordperch_store::{Error, Result};

use crate::gate::{self, Account, Call, Gated, Library, Provider, Request};
use crate::providers::formats::RouterFormat;
use crate::providers::task::{self, Draft, StudyItem, StudySpec, TaskRequest};
use crate::tasks::store::{Handle, Tasks};
use wordperch_intelligence_api::study::model::lines;
pub use wordperch_intelligence_api::study::model::{partial, task_request};

pub const UNAVAILABLE: &str = "local_provider_unavailable";

pub fn study_draft(task: &TaskRequest, text: &str) -> Result<StudyDraft> {
    let draft = RouterFormat::of(task)
        .and_then(|format| format.draft(text, ""))
        .ok_or(Error::Failure(UNAVAILABLE))?;
    match task::check(task, draft) {
        Ok(Draft::StudySet(items)) => Ok(lines(items)),
        _ => Err(Error::Failure(UNAVAILABLE)),
    }
}

pub async fn written<C: crate::Config>(
    gated: &Gated<'_>,
    account: &dyn Account<wordperch_store::Sqlite, crate::Intelligence>,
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
    library: &dyn Library<wordperch_store::Sqlite>,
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

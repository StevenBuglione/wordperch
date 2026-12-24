use crate::rules::study::StudyDraft;
use wordperch_store::{Error, Result};

use crate::gate::{self, Account, Call, Gated, Request};
use crate::providers::formats::RouterFormat;
use crate::providers::task::{self, Draft, TaskRequest};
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
        Draft::Explanation { .. }
        | Draft::Question { .. }
        | Draft::Summary { .. }
        | Draft::Answer { .. }
        | Draft::Entity { .. }
        | Draft::Definition { .. }
        | Draft::Data(_)
        | Draft::Prose { .. } => Err(Error::Failure(UNAVAILABLE)),
    }
}

pub async fn draft<C: crate::Config>(local: gate::Local<'_>, call: Call, task: &TaskRequest) -> Result<StudyDraft> {
    let request = Request {
        passages: i32::try_from(task.passages.len()).unwrap_or(i32::MAX),
        model: call.choice.model.clone(),
    };
    let reply = gate::run_local::<C>(local, call, request).await?;
    study_draft(task, &reply.text)
}

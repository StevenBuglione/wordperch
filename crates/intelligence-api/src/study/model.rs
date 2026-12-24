use crate::Hosts;
use crate::config::Config;
use crate::gate::Account;
use crate::gate::Call;
use crate::gate::Gated;
use crate::rules::ask::StudySource;
use crate::rules::study::StudyDraft;
use crate::rules::study::StudyLine;
use crate::rules::study::StudyRequest;
use std::future::Future;
use wordperch_core::db::Db;
use wordperch_providers_api::task;
use wordperch_providers_api::task::Draft;
use wordperch_providers_api::task::StudyItem;
use wordperch_providers_api::task::StudySpec;
use wordperch_providers_api::task::TaskRequest;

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

pub fn partial(task: &TaskRequest, draft: &Draft) -> Option<StudyDraft> {
    match task::check(task, draft.clone()) {
        Ok(Draft::StudySet(items)) => Some(lines(items)),
        _ => None,
    }
}

pub fn lines(items: Vec<StudyItem>) -> StudyDraft {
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

pub trait ModelCalls<D: Db, I: Hosts<D>> {
    fn written<C: Config<D>>(
        gated: &Gated<'_, D, I>,
        account: &dyn Account<D, I>,
        call: Call,
        task: TaskRequest,
    ) -> impl Future<Output = Result<StudyDraft, D::Failure>> + Send;
}

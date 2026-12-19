use crate::rules::study::StudyLine;
use crate::providers::task::StudyItem;
use crate::providers::task;
use crate::rules::study::StudyDraft;
use crate::providers::task::Draft;
use crate::providers::task::StudySpec;
use crate::providers::task::TaskRequest;
use crate::rules::ask::StudySource;
use crate::rules::study::StudyRequest;
use std::sync::Arc;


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

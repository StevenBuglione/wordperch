use std::sync::Arc;

use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::models::{Form, ModelsCalls as _};
use wordperch_intelligence_api::returning::{ReturningCalls as _, Seen};
use wordperch_intelligence_api::rules::test_me::{self, Chapters, Judged};
use wordperch_providers_api::task;
use wordperch_store::{Error, Result};

use super::super::Api;
use super::super::filling::{Asking, CHANGED, Owned, filled};
use crate::{Ports, Services};

pub(super) const TASK: &str = "quiz";
const FORM: &str = "test_me";
const BUDGET: i64 = 3_000;
const UNUSABLE: &str = "judging_unusable";

pub(super) async fn judged<S: Services>(
    api: &Arc<Api<S>>,
    owned: &Owned,
    (seen, chapters): (&Seen, &Chapters),
    asking: &Asking<S>,
    said: String,
) -> Result<Judged> {
    let place = seen.stopped.as_ref().ok_or(Error::Failure(CHANGED))?.place.clone();
    let judging = test_me::judging(chapters, &asking.title, &said);
    let judging = judging.ok_or(Error::Failure(CHANGED))?;
    let form = Form {
        task: TASK,
        title: format!("Test me on {}", asking.title),
        written: task::Written {
            name: FORM,
            instructions: judging.instructions.clone(),
            prompt: judging.prompt.clone(),
            schema: judging.schema.clone(),
            extras: &[],
            budget: BUDGET,
        },
        passages: judging
            .passages
            .iter()
            .map(|one| utf16::from_units(&one.text))
            .collect(),
        operation: asking.operation.clone(),
    };
    let answer = filled(api, owned, &place, asking, form).await?;
    let (owned, choice, limit) = (owned.clone(), asking.choice.clone(), seen.limit.clone());
    let chapters = chapters.clone();
    api.db(move |store| {
        store.read(|db| {
            S::AiModels::recheck(db, &owned.reader, Some(&owned.book), Some(&choice))?;
            if !S::AiReturning::allows::<Ports<S>>(db, owned.whose(), &place)? {
                return Err(Error::Failure(CHANGED));
            }
            let ahead = S::AiReturning::later(db, &owned.edition, &limit)?;
            test_me::judged(&chapters, &ahead, &judging, &said, &answer).ok_or(Error::Failure(UNUSABLE))
        })
    })
    .await
}

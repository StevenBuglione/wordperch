use std::sync::Arc;

use wordperch_intelligence_api::tasks::model::Task;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_notebook_api::{Goal, Notebook as _};
use wordperch_store::{Error, now_millis};

use super::super::Api;
use super::super::account::Stop;
use super::super::ai::space::ai_on;
use super::filing::{PRIVATE, Work};
use super::whole::{OFF, begin};
use crate::{Ports, Services};

pub(in crate::api) async fn by_hand<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    page: String,
    goal: Goal,
    id: String,
) -> Result<Task, Stop> {
    if !api.config.intelligence.tidying {
        return Err(Stop::Fail(Error::Failure(OFF)));
    }
    let tasks = Arc::clone(api.threads()?.tasks());
    let user = reader.to_owned();
    let trying = api
        .db(move |store| {
            if let Some(known) = tasks.get(&user, &id)? {
                return Ok(Err(known));
            }
            store.write(|tx| {
                let trying = S::Notebook::trying::<Ports<S>>(tx, &user, &page, &goal, &id)?;
                if !ai_on::<S>(tx, &user, &trying.book)? {
                    return Err(Error::Failure(PRIVATE));
                }
                S::Notebook::begin_trial(tx, &user, &trying, now_millis())?;
                Ok(Ok(trying))
            })
        })
        .await?;
    match trying {
        Err(known) => Ok(known),
        Ok(trying) => begin(api, reader, Work::Trial(trying)),
    }
}

pub(super) async fn again<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    failed: &str,
    next: String,
) -> Result<Task, Stop> {
    let (user, failed) = (reader.to_owned(), failed.to_owned());
    let asked = api
        .db(move |store| store.read(|db| S::Notebook::begun_trial(db, &user, &failed)))
        .await?;
    let (page, goal) = asked.ok_or(Error::Failure("ai_task_not_retryable"))?;
    by_hand(api, reader, page, goal, next).await
}

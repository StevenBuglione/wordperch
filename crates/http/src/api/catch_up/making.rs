use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use tokio::sync::watch;
use wordperch_content::contents::Contents;
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::models::{Choice as _, Form, ModelsCalls as _};
use wordperch_intelligence_api::returning::{Made, ReturningCalls as _, Seen};
use wordperch_intelligence_api::rules::ahead::Ahead;
use wordperch_intelligence_api::rules::numbers::Numbers;
use wordperch_intelligence_api::rules::returning::{Cited, Material, Told, material};
use wordperch_intelligence_api::voice::Place;
use wordperch_providers_api::task;
use wordperch_store::{Error, Result, now};

use super::super::Api;
use super::super::filling::{Asking, CHANGED, Owned, filled};
use super::{Look, Page, look};
use crate::{Ports, Services};

pub(super) const TASK: &str = "recap";
const FORM: &str = "catch_up";
const BUDGET: i64 = 5_000;
const UNUSABLE: &str = "catch_up_unusable";
const UNEXPECTED: &str = "unexpected_error";

type Written = Option<Told<Cited>>;

#[derive(Debug, Default)]
pub(in crate::api) struct State {
    making: Mutex<HashMap<Owned, watch::Receiver<Written>>>,
}

pub(super) struct Making<S: Services> {
    api: Arc<Api<S>>,
    owned: Owned,
    done: watch::Sender<Written>,
}

impl<S: Services> Drop for Making<S> {
    fn drop(&mut self) {
        let making = &self.api.catch_up.making;
        making
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.owned);
    }
}

pub(super) enum Turn<S: Services> {
    Ours(Making<S>),
    Theirs(watch::Receiver<Written>),
}

pub(super) fn turn<S: Services>(api: &Arc<Api<S>>, owned: &Owned) -> Turn<S> {
    let mut making = api.catch_up.making.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(theirs) = making.get(owned) {
        return Turn::Theirs(theirs.clone());
    }
    let (done, waiting) = watch::channel(None);
    making.insert(owned.clone(), waiting);
    Turn::Ours(Making {
        api: Arc::clone(api),
        owned: owned.clone(),
        done,
    })
}

async fn seen<S: Services>(api: &Arc<Api<S>>, owned: &Owned) -> Result<Page> {
    Ok(look(api, &owned.reader, &owned.book).await?.page)
}

pub(super) async fn ended<S: Services>(
    api: &Arc<Api<S>>,
    turn: Turn<S>,
    owned: &Owned,
    asking: Asking<S>,
) -> std::result::Result<Page, &'static str> {
    let page = async {
        let told = match turn {
            Turn::Theirs(mut theirs) => {
                while theirs.changed().await.is_ok() {}
                theirs.borrow().clone()
            }
            Turn::Ours(making) => {
                let told = match seen(api, owned).await?.told {
                    Some(told) => Some(told),
                    None => write(api, owned, asking).await?,
                };
                making.done.send_replace(told.clone());
                told
            }
        };
        Ok(seen(api, owned).await?.telling(told))
    };
    page.await.map_err(|error: Error| match error {
        Error::Failure(code) => code,
        error @ (Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_)) => {
            tracing::warn!(%error, "A catch-up stopped");
            UNEXPECTED
        }
    })
}

struct Given {
    seen: Seen,
    place: Place,
    ahead: Ahead,
    material: Material,
    contents: Option<Arc<Contents>>,
}

async fn given<S: Services>(api: &Arc<Api<S>>, owned: &Owned, title: &str) -> Result<Given> {
    let Look { seen, contents, .. } = look(api, &owned.reader, &owned.book).await?;
    let (edition, title) = (owned.edition.clone(), title.to_owned());
    api.db(move |store| {
        let stopped = seen.stopped.as_ref().filter(|_| seen.asks);
        let place = stopped.map(|stopped| stopped.place.clone());
        let place = place.ok_or(Error::Failure(CHANGED))?;
        let numbers = Numbers::of(contents.as_deref());
        Ok(Given {
            place,
            ahead: store.read(|db| S::AiReturning::later(db, &edition, &seen.limit))?,
            material: material(&seen.limit, &numbers, &title).ok_or(Error::Failure(CHANGED))?,
            seen,
            contents,
        })
    })
    .await
}

async fn asked<S: Services>(api: &Arc<Api<S>>, owned: &Owned, asking: &Asking<S>, given: &Given) -> Result<Value> {
    let Material {
        passages,
        instructions,
        prompt,
        schema,
    } = given.material.clone();
    let form = Form {
        task: TASK,
        title: format!("Catch up on {}", asking.title),
        written: task::Written {
            name: FORM,
            instructions,
            prompt,
            schema,
            extras: &[],
            budget: BUDGET,
        },
        passages: passages.iter().map(|one| utf16::from_units(&one.text)).collect(),
        operation: asking.operation.clone(),
    };
    filled(api, owned, &given.place, asking, form).await
}

async fn write<S: Services>(api: &Arc<Api<S>>, owned: &Owned, asking: Asking<S>) -> Result<Written> {
    let given = given(api, owned, &asking.title).await?;
    let answer = asked(api, owned, &asking, &given).await?;
    let owned = owned.clone();
    api.db(move |store| {
        let numbers = Numbers::of(given.contents.as_deref());
        let page = S::AiReturning::judged(&given.seen.limit, &numbers, &given.ahead, &asking.title, &answer);
        let made = Made {
            place: given.place,
            model: asking.choice.model().to_owned(),
            page: page.ok_or(Error::Failure(UNUSABLE))?,
        };
        let told = store.write(|tx| {
            S::AiModels::recheck(tx, &owned.reader, Some(&owned.book), Some(&asking.choice))?;
            S::AiReturning::keep::<Ports<S>>(tx, owned.whose(), &made, now())
        })?;
        Ok(told.map(|told| told.numbered(&numbers)))
    })
    .await
}

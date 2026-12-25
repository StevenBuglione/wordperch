use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::Connection;
use serde_json::Value;
use tokio::sync::watch;
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::models::{Choice as _, Form, ModelsCalls as _};
use wordperch_intelligence_api::returning::{Made, ReturningCalls as _, Seen};
use wordperch_intelligence_api::rules::ahead::Ahead;
use wordperch_intelligence_api::rules::returning::{Cited, Material, Told, material};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_intelligence_api::voice::Place;
use wordperch_providers_api::task;
use wordperch_store::{Error, Result, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::ai::connected::choice_for;
use super::super::running;
use super::{Owned, Page, look};
use crate::hosts::{Choice, Gated, Runner};
use crate::{Ports, Services};

const TASK: &str = "recap";
const FORM: &str = "catch_up";
const BUDGET: i64 = 5_000;
const CHANGED: &str = "intelligence_conflict";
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

pub(super) struct Asking<S: Services> {
    pub(super) choice: Choice<S>,
    pub(super) title: String,
    pub(super) operation: String,
}

struct Reading<S: Services> {
    _api: std::marker::PhantomData<fn() -> S>,
    owned: Owned,
    place: Place,
    title: String,
}

impl<S: Services> wordperch_intelligence_api::gate::Library<wordperch_store::Sqlite> for Reading<S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async { Ok(self.title.clone()) })
    }

    fn evidence(&self, db: &Connection) -> Result<()> {
        if S::AiReturning::allows::<Ports<S>>(db, self.owned.whose(), &self.place)? {
            Ok(())
        } else {
            Err(Error::Failure(CHANGED))
        }
    }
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

pub(super) async fn choice<S: Services>(
    api: &Arc<Api<S>>,
    owned: &Owned,
) -> std::result::Result<Option<Choice<S>>, Stop> {
    let wanted = choice_for(api, &owned.reader, Some(&owned.book), TASK, None).await?;
    let routes = running::routes_for(api, &owned.reader).await?;
    let owned = owned.clone();
    let found = api
        .db(move |store| {
            store.read(|db| {
                let (reader, book) = (&owned.reader, Some(owned.book.as_str()));
                S::AiModels::resolve(db, reader, book, TASK, wanted.as_deref(), &routes)
            })
        })
        .await;
    match found {
        Err(Error::Failure(code)) => {
            tracing::info!(code, "No AI can write this catch-up");
            Ok(None)
        }
        found => Ok(found?),
    }
}

async fn seen<S: Services>(api: &Arc<Api<S>>, owned: &Owned) -> Result<Page> {
    let owned = owned.clone();
    let look = api
        .db(move |store| look::<S>(store, &owned.reader, &owned.book))
        .await?;
    Ok(look.page)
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
}

async fn given<S: Services>(api: &Arc<Api<S>>, owned: &Owned, title: &str) -> Result<Given> {
    let (owned, title) = (owned.clone(), title.to_owned());
    api.db(move |store| {
        store.read(|db| {
            let seen = S::AiReturning::seen::<Ports<S>>(db, owned.whose())?;
            let stopped = seen.stopped.as_ref().filter(|_| seen.asks);
            let place = stopped.map(|stopped| stopped.place.clone());
            let place = place.ok_or(Error::Failure(CHANGED))?;
            Ok(Given {
                place,
                ahead: S::AiReturning::later(db, &owned.edition, &seen.limit)?,
                material: material(&seen.limit, &title).ok_or(Error::Failure(CHANGED))?,
                seen,
            })
        })
    })
    .await
}

async fn asked<S: Services>(api: &Arc<Api<S>>, owned: &Owned, asking: &Asking<S>, given: &Given) -> Result<Value> {
    let tasks = Arc::clone(api.threads()?.tasks());
    let reading = Reading::<S> {
        _api: std::marker::PhantomData,
        owned: owned.clone(),
        place: given.place.clone(),
        title: asking.title.clone(),
    };
    let runner = Runner::<'_, S> {
        gated: Gated::<'_, S> {
            tasks: &tasks,
            current: None,
            link: None,
            library: &reading,
            runs: running::RUNS,
        },
        reader: &owned.reader,
        book: Some(&owned.book),
    };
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
            budget: BUDGET,
        },
        passages: passages.iter().map(|one| utf16::from_units(&one.text)).collect(),
        operation: asking.operation.clone(),
    };
    Ok(S::AiModels::run_form::<Ports<S>>(&runner, &asking.choice, form)
        .await?
        .answer)
}

async fn write<S: Services>(api: &Arc<Api<S>>, owned: &Owned, asking: Asking<S>) -> Result<Written> {
    let given = given(api, owned, &asking.title).await?;
    let answer = asked(api, owned, &asking, &given).await?;
    let owned = owned.clone();
    api.db(move |store| {
        let told = S::AiReturning::judged(&given.seen.limit, &given.ahead, &asking.title, &answer);
        let made = Made {
            place: given.place,
            model: asking.choice.model().to_owned(),
            told: told.ok_or(Error::Failure(UNUSABLE))?,
        };
        store.write(|tx| {
            S::AiModels::recheck(tx, &owned.reader, Some(&owned.book), Some(&asking.choice))?;
            S::AiReturning::keep::<Ports<S>>(tx, owned.whose(), &made, now())
        })
    })
    .await
}

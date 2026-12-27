use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::models::{Chat, Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::gate::{Library, Route};
use wordperch_intelligence_api::rules::ask::Prose;
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::tasks::problems::STOPPED;
use wordperch_intelligence_api::tasks::store::{Link, Start, Tasks as _};
use wordperch_store::{Error, Result, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::Reader;
use super::super::running;
use super::super::tv::lent;
use super::{choose, read_current, refused};
use crate::hosts::{Gated, Runner};
use crate::{Ports, Services};

struct SignedIn<S: Services> {
    reader: Reader,
    services: std::marker::PhantomData<fn() -> S>,
}

impl<S: Services> Library<wordperch_store::Sqlite> for SignedIn<S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async { Err(Error::Failure("book_not_found")) })
    }

    fn evidence(&self, db: &Connection, route: &Route) -> Result<()> {
        lent::lent::<S>(db, self.reader.device.as_deref(), route.by_use)?;
        if S::AccountsReader::still_current(db, &self.reader.grant, &self.reader.connection, now())? {
            Ok(())
        } else {
            Err(Error::Failure("sign_in_required"))
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::api) struct Turned<'a> {
    pub(in crate::api) choice: &'a ModelChoice,
    pub(in crate::api) operation: &'a str,
    pub(in crate::api) link: Option<&'a Link>,
    pub(in crate::api) over: Option<&'a AtomicBool>,
}

impl Turned<'_> {
    pub(super) fn wanted(&self) -> Result<()> {
        if self.over.is_some_and(|over| over.load(Ordering::Acquire)) {
            return Err(Error::Failure(STOPPED));
        }
        Ok(())
    }
}

pub(in crate::api) async fn talk<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    chat: Chat,
    asked: Turned<'_>,
) -> std::result::Result<Prose, Stop> {
    let (account, model) = (asked.choice.account.clone(), asked.choice.model.as_deref());
    let choice = choose(api, reader, None, "ask", Some(account), model).await?;
    let choice = choice.ok_or_else(|| refused("ai_model_required"))?;
    if !choice.prose() {
        return Err(refused("provider_task_unsupported"));
    }
    lent::begin(api, reader, asked.operation, choice.gate().route.by_use).await?;
    let tasks = running::tasks(api)?;
    let library = SignedIn::<S> {
        reader: reader.clone(),
        services: std::marker::PhantomData,
    };
    let mut start = Start::new(
        Some(reader.grant.id.clone()),
        asked.operation.to_owned(),
        S::AiLedger::kind("ask", false),
        &chat.title,
    );
    start.provider = Some(choice.provider());
    let written = tasks
        .within(None, asked.link, start, |handle| {
            let (tasks, library, choice) = (&tasks, &library, &choice);
            async move {
                asked.wanted()?;
                let gated: Gated<'_, S> = Gated::<'_, S> {
                    tasks,
                    current: Some(&handle),
                    link: None,
                    library,
                    runs: running::RUNS,
                };
                let runner: Runner<'_, S> = Runner::<'_, S> {
                    gated,
                    reader: &reader.grant.id,
                    book: None,
                };
                S::AiModels::run_chat::<Ports<S>>(&runner, choice, chat, Some(asked.operation)).await
            }
        })
        .await?;
    read_current(api, reader, move |db, user| {
        S::AiModels::recheck(db, user, None, Some(&choice))
    })
    .await?;
    Ok(written)
}

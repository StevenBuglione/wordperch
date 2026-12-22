use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::models::{Chat, Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::gate::Library;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::rules::ask::Prose;
use wordperch_intelligence_api::tasks::store::{Start, Tasks as _};
use wordperch_intelligence_api::threads::Question;
use wordperch_store::{Error, Result, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::Reader;
use super::super::running;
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

    fn evidence(&self, db: &Connection) -> Result<()> {
        if S::AccountsReader::still_current(db, &self.reader.grant, &self.reader.connection, now())? {
            Ok(())
        } else {
            Err(Error::Failure("sign_in_required"))
        }
    }
}

pub(in crate::api) async fn talk<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    chat: Chat,
    question: &Question,
) -> std::result::Result<Prose, Stop> {
    let (account, model) = (question.choice.account.clone(), question.choice.model.as_deref());
    let choice = choose(api, reader, None, "ask", Some(account), model).await?;
    let choice = choice.ok_or_else(|| refused("ai_model_required"))?;
    if !choice.prose() {
        return Err(refused("provider_task_unsupported"));
    }
    let tasks = running::tasks(api)?;
    let library = SignedIn::<S> {
        reader: reader.clone(),
        services: std::marker::PhantomData,
    };
    let mut start = Start::new(
        Some(reader.grant.id.clone()),
        question.operation.clone(),
        S::AiLedger::kind("ask", false),
        utf16::take(&chat.question, 300).as_ref(),
    );
    start.provider = Some(choice.provider());
    let written = tasks
        .within(None, Some(&question.link), start, |handle| {
            let (tasks, library, choice) = (&tasks, &library, &choice);
            async move {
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
                S::AiModels::run_chat::<Ports<S>>(&runner, choice, chat, Some(&question.operation)).await
            }
        })
        .await?;
    read_current(api, reader, move |db, user| {
        S::AiModels::recheck(db, user, None, Some(&choice))
    })
    .await?;
    Ok(written)
}

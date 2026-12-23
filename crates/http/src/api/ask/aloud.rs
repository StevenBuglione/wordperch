use std::sync::Arc;

use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::models::{Chat, Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::rules::ask as asking;
use wordperch_intelligence_api::rules::history::{self, History};
use wordperch_intelligence_api::tasks::store::{Start, Tasks as _};
use wordperch_intelligence_api::voice::session::Question;

use super::open::{Turned, talk};
use super::{LONGEST_QUESTION, choose, refused, scope_of};
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog::Reader;
use crate::api::running::{self, Calls};
use crate::{Ports, Services};

pub(in crate::api) async fn aloud<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: Option<&str>,
    asked: (Question, History),
    turned: Turned<'_>,
) -> Result<String, Stop> {
    let (question, history) = asked;
    let title = utf16::take(&question.text, LONGEST_QUESTION).into_owned();
    let mut chat = Chat {
        title: title.clone(),
        question: question.text,
        history,
        about: None,
        passages: Vec::new(),
        aloud: Some(question.aloud),
    };
    let Some(book) = book else {
        return Ok(talk(api, reader, chat, turned).await?.text);
    };
    let (name, edition, scope) = scope_of(api, reader, book).await?;
    let (account, model) = (Some(turned.choice.account.clone()), turned.choice.model.as_deref());
    let choice = choose(api, reader, Some(book), "ask", account, model).await?;
    let choice = choice.filter(|choice| choice.prose());
    let choice = choice.ok_or_else(|| refused("ai_model_required"))?;
    chat.about = Some(history::about(&name, &scope));
    chat.passages = asking::for_model(&scope, &title, None).brief.excerpts;
    let tasks = running::tasks(api)?;
    let calls = Calls {
        api: Arc::clone(api),
        reader: reader.clone(),
        book: book.to_owned(),
        edition,
        scope: Arc::new(scope),
        note: None,
    };
    let mut start = Start::new(
        Some(reader.grant.id.clone()),
        turned.operation.to_owned(),
        S::AiLedger::kind("ask", false),
        &title,
    );
    start.book = Some(book.to_owned());
    start.provider = Some(choice.provider());
    let (calls, choice) = (&calls, &choice);
    let written = tasks
        .within(None, turned.link, start, |handle| {
            let tasks = &tasks;
            async move {
                turned.wanted()?;
                let runner = calls.runner(calls.gated(tasks, Some(&handle), None));
                S::AiModels::run_chat::<Ports<S>>(&runner, choice, chat, Some(turned.operation)).await
            }
        })
        .await?;
    super::checked(&calls.api, calls, Some(choice)).await?;
    Ok(written.text)
}

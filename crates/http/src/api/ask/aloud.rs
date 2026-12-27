use std::sync::Arc;

use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::models::{Chat, Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::rules::ask as asking;
use wordperch_intelligence_api::rules::history::{self, History};
use wordperch_intelligence_api::rules::spaces::KeyFilter;
use wordperch_intelligence_api::tasks::store::{Start, Tasks as _};
use wordperch_intelligence_api::voice::session::Question;
use wordperch_store::Store;

use super::open::{Turned, talk};
use super::{LONGEST_QUESTION, choose, refused, scope_of};
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::ai::space::noted::{Around, Noted, notes};
use crate::api::catalog::Reader;
use crate::api::running::{self, Calls};
use crate::api::voice::chat;
use crate::api::voice::helper::About;
use crate::{Ports, Services};

pub(in crate::api) async fn aloud<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    about: &About,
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
        several: false,
        known: None,
        notes: None,
        passages: Vec::new(),
        aloud: Some(question.aloud),
        drawing: None,
    };
    let (who, book, words) = (reader.grant.id.clone(), about.book.clone(), chat.question.clone());
    let noted = move |store: &Store| {
        let around = book.as_deref().map_or(Around::Anything, Around::Book);
        store.read(|db| notes::<S>(db, &who, around, &words, Noted::Spoken))
    };
    let Some(book) = about.book.as_deref() else {
        chat.notes = api.db(noted).await?;
        return Ok(talk(api, reader, chat, turned).await?.text);
    };
    let (name, edition, scope) = scope_of(api, reader, book).await?;
    let (account, model) = (Some(turned.choice.account.clone()), turned.choice.model.as_deref());
    let choice = choose(api, reader, Some(book), "ask", account, model).await?;
    let choice = choice.filter(wordperch_intelligence_api::assistant::models::Choice::prose);
    let choice = choice.ok_or_else(|| refused("ai_model_required"))?;
    chat.about = Some(history::about(&name, &scope));
    chat.passages = asking::for_model(&scope, &title, None).brief.excerpts;
    let space = if about.saves {
        let thread = about.thread.as_deref();
        chat::space(api, &reader.grant.id, book, thread, turned.operation).await
    } else {
        None
    };
    let (_ledger, known) = space.unzip();
    chat.known = known.flatten();
    chat.notes = api.db(noted).await?;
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
    let mut keys = KeyFilter::default();
    let said = keys.push(&written.text);
    Ok(said + &keys.finish())
}

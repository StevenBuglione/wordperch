use std::sync::Arc;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::{Filter, NewThread, Outgoing, Question, ThreadChange, Threads as _};

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse as _, Response};
use wordperch_core::utf16;
use wordperch_intelligence_api::assistant::answers;
use wordperch_intelligence_api::assistant::models::Chat;
use wordperch_intelligence_api::assistant::pictures::with_pictures;
use wordperch_intelligence_api::rules::conversation::message_text;
use wordperch_intelligence_api::rules::history::history;
use wordperch_intelligence_api::rules::spaces::{settle_text, with_sources};
use wordperch_intelligence_api::spaces::{SharedLedger, Space, SpacesCalls as _, open};
use wordperch_intelligence_api::tasks::model::{Message, Part, Role};
use wordperch_signals::hub::Forget;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::{Call, Stop, id_in};
use super::super::ask::Turned;
use super::super::chapter_names;
use super::super::reading::param;
use super::super::support::private;
use super::connected::connected;
use super::projects::answer::project_answer;
use super::space;
use super::space::noted::{Around, Noted, notes};
use super::{account_ids, accounts, again, early_reader, on_threads, reader_id, reply, trust};
use crate::Services;
use crate::api::access::{Token, private_to_ai};
use crate::hosts::{Answerer, SharedAccounts};

const LARGEST_MESSAGE: usize = 128 * 1024;

pub(super) async fn threads_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    let mut filter = Filter {
        book: param(parts, "book"),
        project: param(parts, "project"),
        mode: param(parts, "mode"),
        q: param(parts, "q"),
        archived: param(parts, "archived").as_deref() == Some("true"),
        fences: None,
    };
    let ids = account_ids(api, &reader).await?;
    let list = on_threads(api, move |t| {
        let store = t.tasks().store();
        let within = filter.project.clone().map(Space::Project);
        let within = within.or_else(|| filter.book.clone().map(Space::Book));
        filter.fences = Some(space::fences::<S>(store, &reader, within.as_ref())?);
        store.read(|db| t.list(db, &reader, &filter, &accounts::<S>(reader.clone(), ids.clone())))
    })
    .await?;
    Ok(reply(&list))
}

async fn may_ask<S: Services>(api: &Arc<Api<S>>, token: Option<&Token>, display: bool) -> Result<(), Stop> {
    if !display {
        return Ok(());
    }
    let reader = super::super::catalog::reader(api, token.cloned(), display).await?;
    super::super::tv::lent::may_ask(api, reader.device.as_deref(), false).await
}

pub(super) async fn create_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, display).await?;
    let input: NewThread = call.json(4096, "invalid_ai_thread").await.map_err(again)?;
    may_ask(api, token.as_ref(), display).await?;
    let title = match &input.book {
        Some(book) => {
            let opened = super::super::catalog::reader(api, token, display).await?;
            Some(super::super::book::with_book_titled(api, &opened, book).await?)
        }
        None => None,
    };
    let id = wordperch_store::uuid()?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.create(
            &reader,
            &input,
            title.as_deref(),
            &id,
            &accounts::<S>(reader.clone(), ids.clone()),
        )
    })
    .await?;
    Ok(reply(&thread))
}

pub(super) async fn thread_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    let (reader, _) = early_reader(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let asking = reader.clone();
    let mut page = on_threads(api, move |t| {
        let store = t.tasks().store();
        let mut page = store.read(|db| t.page(db, &reader, &id, &accounts::<S>(reader.clone(), ids.clone())))?;
        space::name_sources::<S>(store, &reader, &page.thread.id, &mut page.messages)?;
        Ok(page)
    })
    .await?;
    if let Some(book) = &page.thread.book {
        chapter_names::citations(api, &asking, book, &mut page.messages).await;
    }
    Ok(reply(&page))
}

pub(super) async fn change_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, _) = reader_id(api, &call.parts, display).await?;
    let input: ThreadChange = call.json(4096, "invalid_ai_thread").await.map_err(again)?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        let store = t.tasks().store();
        let settle = |renamed: Option<&str>| {
            let books = store.read(|db| S::AiSpaces::books_of_chat(db, &reader, &id))?;
            space::settle_all::<S>(store, &reader, &books, renamed)
        };
        if input.project.is_some() {
            settle(None)?;
        }
        let thread = t.change(&reader, &id, &input, &accounts::<S>(reader.clone(), ids.clone()))?;
        if input.title.is_some() {
            settle(Some(&id))?;
        }
        Ok(thread)
    })
    .await?;
    Ok(reply(&thread))
}

pub(super) async fn delete_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let gone = Forget::Thread {
        reader: reader.clone(),
        thread: id.clone(),
    };
    on_threads(api, move |t| {
        t.delete(&reader, &id, &accounts::<S>(reader.clone(), ids.clone()))
    })
    .await?;
    wordperch_signals::hub::forget(gone);
    let mut response = StatusCode::NO_CONTENT.into_response();
    private(response.headers_mut());
    Ok(response)
}

pub(super) async fn stop_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, display).await?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    let ids = account_ids(api, &reader).await?;
    let thread = on_threads(api, move |t| {
        t.stop(&reader, &id, &accounts::<S>(reader.clone(), ids.clone()))
    })
    .await?;
    Ok(reply(&thread))
}

pub(super) async fn send_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
    display: bool,
) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, display).await?;
    let input: Outgoing = call.json(LARGEST_MESSAGE, "ai_message_too_long").await.map_err(again)?;
    id_in(&id, 1..=64, "ai_thread_not_found")?;
    may_ask(api, token.as_ref(), display).await?;
    api.floor.wrote(&reader, &input.operation_id);
    let answerer = answers(Arc::clone(api), token, display);
    let ids = account_ids(api, &reader).await?;
    let shared: SharedAccounts<S> = Arc::new(accounts::<S>(reader.clone(), ids));
    let post = |input: Outgoing| {
        let (reader, id, shared, answerer) = (reader.clone(), id.clone(), Arc::clone(&shared), Arc::clone(&answerer));
        on_threads(api, move |t| t.send(&reader, &id, &input, &shared, answerer))
    };
    let sent = match post(input.clone()).await {
        Err(Stop::Fail(Error::Failure("ai_model_required"))) => {
            let choice = connected(api, &reader).await?;
            post(Outgoing { choice, ..input }).await?
        }
        first => first?,
    };
    Ok(reply(&sent))
}

fn answers<S: Services>(api: Arc<Api<S>>, token: Option<Token>, display: bool) -> Answerer {
    Arc::new(move |question: Question| {
        let (api, token) = (Arc::clone(&api), token.clone());
        Box::pin(async move { thread_answer(&api, token, display, question).await.map_err(failed) })
    })
}

fn failed(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) => error,
        Stop::Library(code) => Error::Failure(code),
        Stop::Reply(_) => Error::Failure("server_error"),
    }
}

pub(super) fn text_of(message: &Message) -> String {
    message
        .parts
        .iter()
        .find_map(|p| {
            if let Part::Text { text } = p {
                Some(text.clone())
            } else {
                None
            }
        })
        .unwrap_or_default()
}

fn quote_of(message: &Message) -> Option<&str> {
    message
        .context
        .iter()
        .find_map(|c| c.quote.as_deref().filter(|q| !utf16::is_blank(q)))
}

async fn quotes_no_private_book<S: Services>(api: &Arc<Api<S>>, reader: &str, message: &Message) -> Result<(), Stop> {
    let quoted: Vec<String> = message.context.iter().filter_map(|c| c.book.clone()).collect();
    if quoted.is_empty() {
        return Ok(());
    }
    let reader = reader.to_owned();
    let private = api.db(move |store| {
        store.read(|db| {
            let quoted: Vec<&str> = quoted.iter().map(String::as_str).collect();
            private_to_ai::<S>(db, &reader, &quoted)
        })
    });
    if private.await?.contains(&true) {
        return Err(Stop::Fail(Error::Failure("intelligence_book_private")));
    }
    Ok(())
}

async fn open_answer<S: Services>(
    api: &Arc<Api<S>>,
    reader: &super::super::catalog::Reader,
    question: Question,
) -> Result<wordperch_intelligence_api::threads::Answer, Stop> {
    let ledger = SharedLedger::default();
    let (who, words, shared) = (reader.grant.id.clone(), text_of(&question.message), Arc::clone(&ledger));
    let noted = api
        .db(move |store| store.read(|db| notes::<S>(db, &who, Around::Anything, &words, Noted::Written(&shared))))
        .await?;
    let chat = Chat {
        title: utf16::take(&text_of(&question.message), 300).into_owned(),
        question: message_text(&question.message),
        history: history(&question.earlier),
        notes: noted,
        ..Chat::default()
    };
    let turned = Turned {
        choice: &question.choice,
        operation: &question.operation,
        link: Some(&question.link),
        over: None,
    };
    let written = Box::pin(super::super::ask::talk(api, reader, chat, turned)).await?;
    let mut ledger = open(&ledger);
    let text = settle_text(&written.text, &mut ledger);
    Ok(with_sources(answers::chat_parts(text), &ledger))
}

async fn thread_answer<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
    question: Question,
) -> Result<wordperch_intelligence_api::threads::Answer, Stop> {
    let reader = super::super::catalog::reader(api, token, display).await?;
    let id = reader.grant.id.clone();
    Box::pin(quotes_no_private_book(api, &id, &question.message)).await?;
    if let Some(project) = question.thread.project.clone() {
        return Box::pin(project_answer(api, &reader, &project, question)).await;
    }
    let Some(book) = question.thread.book.clone() else {
        return Box::pin(open_answer(api, &reader, question)).await;
    };
    space::begin(api, &id, &Space::Book(book.clone())).await?;
    let opened = api.ledgers.open(&id, &question.thread.id, &question.operation);
    let answered = Box::pin(book_answer(api, &reader, &book, display, &question, &opened.ledger)).await;
    let depends = space::finish(api, &id, &question.thread.id).await?;
    let ledger = open(&opened.ledger);
    let answer = with_pictures(with_sources(answered?, &ledger), &ledger.pictures);
    drop(ledger);
    Ok(wordperch_intelligence_api::threads::Answer { depends, ..answer })
}

async fn book_answer<S: Services>(
    api: &Arc<Api<S>>,
    reader: &super::super::catalog::Reader,
    book: &str,
    display: bool,
    question: &Question,
    ledger: &SharedLedger,
) -> Result<wordperch_intelligence_api::threads::Answer, Stop> {
    let text = text_of(&question.message);
    let choice = Some(question.choice.account.clone());
    match question.thread.mode.as_str() {
        "ask" | "explain" => {
            let previous = question
                .earlier
                .iter()
                .rev()
                .find(|m| m.role == Role::Reader)
                .map(text_of);
            let input = super::super::ask::AskInput {
                question: answers::explained(&text, quote_of(&question.message)),
                previous: previous.map(|p| utf16::take(&p, 300).into_owned()),
                note_id: None,
                choice,
                operation_id: Some(question.operation.clone()),
                model: question.choice.model.clone(),
            };
            let chat = super::super::ask::InChat { question, ledger };
            let answer = Box::pin(super::super::ask::ask(api, reader, book, input, Some(chat))).await?;
            Ok(answers::ask_parts(&answer))
        }
        "words" if !display => {
            let input = super::super::ask::WordRequest {
                word: text,
                sentence: None,
                translate_to: None,
                define: true,
                choice,
                location: None,
                operation_id: Some(question.operation.clone()),
                model: question.choice.model.clone(),
            };
            let dictionary = super::super::ask::dictionary()?;
            let link = Some(&question.link);
            let word = Box::pin(super::super::ask::word(api, reader, book, input, dictionary, link)).await?;
            Ok(answers::word_parts(&word))
        }
        _ => Err(Stop::Fail(Error::Failure("ai_thread_mode_unsupported"))),
    }
}

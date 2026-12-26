use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use wordperch_contract::types::{
    ChapterQuestion, ChapterQuestionAnswer, ChapterQuestionBack, ChapterQuestionShown, ChapterQuestions, StudySource,
};
use wordperch_core::reading::shared::is_uuid;
use wordperch_intelligence_api::preferences::PreferencesCalls as _;
use wordperch_notebook_api::{Asks, ComesBack, Notebook as _, Offered, Packet, QUESTION_GONE, Wonder};
use wordperch_store::{Connection, Error, Store, now_millis};

use super::account::{Call, Private, Stop, finish, token};
use super::catalog::{Reader, reader};
use super::support::{json, private};
use super::{Api, segment};
use crate::{Ports, Services};

const LARGEST: usize = 512;
const INVALID: &str = "invalid_question";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Offered { book: String },
    Answer { book: String, question: String },
    Shown { book: String, question: String },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (book, rest) = local.strip_prefix("books/")?.split_once('/')?;
    let book = segment(book)?;
    let rest = rest.strip_prefix("question")?;
    if rest.is_empty() {
        return (*method == Method::GET).then_some(Route::Offered { book });
    }
    let question = rest.strip_prefix('/')?;
    if *method != Method::POST {
        return None;
    }
    match question.strip_suffix("/shown") {
        Some(question) => segment(question).map(|question| Route::Shown { book, question }),
        None => segment(question).map(|question| Route::Answer { book, question }),
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Offered { book } => offered(api, &call.parts, book).await,
        Route::Answer { book, question } => answer(api, &mut call, book, question).await,
        Route::Shown { book, question } => shown(api, &mut call, book, question).await,
    };
    Ok(finish(Private::Before, result))
}

fn wanted<S: Services>(db: &Connection, reader: &str) -> wordperch_store::Result<bool> {
    let settings = S::AiPreferences::read(db, reader)?.settings;
    Ok(settings.keeps_notes() && settings.asks_about_chapters())
}

pub(super) fn wondering<S: Services>(
    store: &Store,
    reader: &str,
    packet: Option<Packet>,
) -> wordperch_store::Result<Option<Packet>> {
    let Some(packet) = packet else {
        return Ok(None);
    };
    let wanted = store.read(|db| {
        Ok::<_, Error>((
            wanted::<S>(db, reader)?,
            S::Notebook::chapter_questions_passed_over(db, reader)?,
        ))
    })?;
    match wanted {
        (true, false) => return Ok(Some(packet)),
        (true, true) => store.write(|tx| {
            S::AiPreferences::stop_asking_about_chapters(tx, reader)?;
            S::Notebook::start_counting_chapter_questions_again(tx, reader)
        })?,
        (false, _) => {}
    }
    Ok(Some(Packet {
        wonder: Wonder::default(),
        ..packet
    }))
}

fn asked(asks: Asks) -> ChapterQuestion {
    ChapterQuestion {
        id: asks.id,
        chapter: asks.chapter,
        text: asks.text,
        choices: asks.choices.to_vec(),
    }
}

fn came_back(back: ComesBack) -> ChapterQuestionBack {
    ChapterQuestionBack {
        id: back.id,
        chapter: back.chapter,
        thought: back.thought,
        text: back.text,
        quote: StudySource {
            chapter: back.said_in,
            href: back.source.href,
            start: back.source.start,
            end: back.source.end,
            quote: back.quote,
            names: None,
            highlighted: None,
        },
    }
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: &str) -> Result<Reader, Stop> {
    let token = token(api, parts, false).await?;
    let reader = reader(api, token, false).await?;
    super::book::with_book(api, &reader, book).await?;
    Ok(reader)
}

async fn offered<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, &book).await?.grant.id;
    let found = api
        .db(move |store| {
            store.read(|db| {
                if !wanted::<S>(db, &reader)? || S::Notebook::chapter_questions_passed_over(db, &reader)? {
                    return Ok(None);
                }
                S::Notebook::chapter_question::<Ports<S>>(db, &reader, &book)
            })
        })
        .await?;
    let (ask, back) = match found {
        Some(Offered::Asks(asks)) => (Some(asked(asks)), None),
        Some(Offered::ComesBack(back)) => (None, Some(came_back(back))),
        None => (None, None),
    };
    let mut reply = json(StatusCode::OK, &ChapterQuestions { ask, back });
    private(reply.headers_mut());
    Ok(reply)
}

fn kept() -> Response {
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    reply
}

fn named(question: &str) -> Result<(), Stop> {
    if is_uuid(question) {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure(QUESTION_GONE)))
    }
}

async fn answer<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    question: String,
) -> Result<Response, Stop> {
    super::ai::trust(api, &call.parts)?;
    let given: ChapterQuestionAnswer = call.json(LARGEST, INVALID).await.map_err(super::ai::again)?;
    let choice = match given.choice {
        None => None,
        Some(choice @ 0..=1) => u8::try_from(choice).ok(),
        Some(_) => return Err(Stop::Fail(Error::Failure(INVALID))),
    };
    named(&question)?;
    let reader = signed_in(api, &call.parts, &book).await?.grant.id;
    api.db(move |store| {
        store.write(|tx| {
            S::Notebook::answer_chapter_question::<Ports<S>>(tx, &reader, &book, &question, choice, now_millis())
        })
    })
    .await?;
    Ok(kept())
}

async fn shown<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    question: String,
) -> Result<Response, Stop> {
    super::ai::trust(api, &call.parts)?;
    let given: ChapterQuestionShown = call.json(LARGEST, INVALID).await.map_err(super::ai::again)?;
    if !is_uuid(&given.operation_id) {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    }
    named(&question)?;
    let reader = signed_in(api, &call.parts, &book).await?.grant.id;
    api.db(move |store| {
        store.write(|tx| {
            let operation = &given.operation_id;
            S::Notebook::chapter_question_shown::<Ports<S>>(tx, &reader, &book, &question, operation, now_millis())
        })
    })
    .await?;
    Ok(kept())
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

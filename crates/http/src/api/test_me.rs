use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use wordperch_core::reading::shared::is_uuid;
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Seen};
use wordperch_intelligence_api::rules::test_me::{Chapters, Judged, Kept, Kind, Question, Round, chapters, round};
use wordperch_library_api::notes::Notes as _;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, token};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::filling::{self, Asking, Owned, stream};
use super::prepare::contents;
use super::support::{json, private};
use super::tv::lent;
use crate::{Ports, Services};

mod judging;

const LARGEST: usize = 16 * 1024;
const INVALID: &str = "invalid_question";

#[derive(Debug, Clone)]
pub(super) enum Route {
    Show { book: String, display: bool },
    Judge { book: String, display: bool },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Answered {
    operation_id: String,
    round: String,
    question: String,
    said: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Making,
    Ready,
    None,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
struct Verdict {
    state: State,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    judged: Option<Judged>,
}

impl From<State> for Verdict {
    fn from(state: State) -> Self {
        Self { state, judged: None }
    }
}

struct Look {
    round: Round,
    chapters: Chapters,
    seen: Seen,
    owned: Option<Owned>,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, local) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let local = local.strip_prefix("books/")?;
    if let Some(book) = local.strip_suffix("/test-me") {
        let book = super::segment(book)?;
        return (*method == Method::GET).then_some(Route::Show { book, display });
    }
    let book = super::segment(local.strip_suffix("/test-me/words")?)?;
    (*method == Method::POST).then_some(Route::Judge { book, display })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Show { book, display } => show(api, &call.parts, book, display).await,
        Route::Judge { book, display } => judge(api, &mut call, book, display).await,
    };
    Ok(finish(Private::Before, result))
}

async fn look<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    (book, title): (&str, &str),
) -> wordperch_store::Result<Look> {
    let (reader, book, title) = (reader.to_owned(), book.to_owned(), title.to_owned());
    let (owned, seen) = api
        .db(move |store| {
            store.read(|db| {
                let Some(edition) = S::LibraryNotes::edition_for(db, &reader, &book)? else {
                    return Ok::<_, Error>((None, Seen::default()));
                };
                let owned = Owned { reader, book, edition };
                let seen = S::AiReturning::seen::<Ports<S>>(db, owned.whose())?;
                Ok((Some(owned), seen))
            })
        })
        .await?;
    let contents = match &owned {
        Some(owned) => contents::of_edition(api, &owned.edition).await,
        None => None,
    };
    api.db(move |_| {
        let kept = Kept {
            told: seen.told.as_ref(),
            ask: seen.ask.as_ref(),
        };
        let place = seen.stopped.as_ref().map(|stopped| &stopped.place);
        let here = place.map(|place| (place.href.as_str(), place.offset));
        let chapters = chapters(&seen.limit, kept, here, (&title, contents.as_deref()));
        let edition = owned.as_ref().map_or("", |owned| owned.edition.as_str());
        let place = here.map_or_else(String::new, |(href, offset)| format!("{href}\n{offset}"));
        let round = round(&chapters, seen.asks, &format!("{edition}\n{place}"));
        Ok(Look {
            round,
            chapters,
            seen,
            owned,
        })
    })
    .await
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await?;
    reader(api, token, display).await
}

async fn show<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let mut look = look(api, &reader.grant.id, (&book, &title)).await?;
    let judges = match &look.owned {
        Some(owned) => {
            let choice = filling::choice(api, owned, judging::TASK).await?;
            let by_use = choice.as_ref().is_some_and(|choice| choice.gate().route.by_use);
            choice.is_some() && lent::may_ask(api, reader.device.as_deref(), by_use).await.is_ok()
        }
        None => false,
    };
    for judged in look
        .round
        .questions
        .iter_mut()
        .filter_map(|question| question.judged.as_mut())
    {
        *judged &= judges;
    }
    let mut reply = json(StatusCode::OK, &look.round);
    private(reply.headers_mut());
    Ok(reply)
}

async fn judge<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    super::ai::trust(api, &call.parts)?;
    let answered: Answered = call.json(LARGEST, INVALID).await.map_err(super::ai::again)?;
    let said = wordperch_intelligence_api::rules::test_me::said(&answered.said).map(str::to_owned);
    let Some(said) = said.filter(|_| is_uuid(&answered.operation_id)) else {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    };
    let reader = signed_in(api, &call.parts, display).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let look = look(api, &reader.grant.id, (&book, &title)).await?;
    if look.round.round != answered.round {
        return Ok(stream(&Verdict::from(State::None), None));
    }
    let asked = |question: &&Question| question.kind == Kind::Words && question.id == answered.question;
    let Some(question) = look.round.questions.iter().find(asked) else {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    };
    let Some(owned) = look.owned.filter(|_| question.judged == Some(true)) else {
        return Ok(stream(&Verdict::from(State::None), None));
    };
    let Some(choice) = filling::choice(api, &owned, judging::TASK).await? else {
        return Ok(stream(&Verdict::from(State::None), None));
    };
    lent::begin(api, &reader, &answered.operation_id, choice.gate().route.by_use).await?;
    if filling::known(api, &owned.reader, &answered.operation_id).await? {
        return Ok(stream(&Verdict::from(State::Failed), None));
    }
    let asking = Asking {
        choice,
        title,
        operation: answered.operation_id,
        tv: reader.device,
    };
    let (send, rest) = oneshot::channel();
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let verdict = match Box::pin(judging::judged(
            &api,
            &owned,
            (&look.seen, &look.chapters),
            &asking,
            said,
        ))
        .await
        {
            Ok(judged) => Verdict {
                state: State::Ready,
                judged: Some(judged),
            },
            Err(Error::Failure(code)) => {
                tracing::info!(code, "An answer was not judged");
                State::Failed.into()
            }
            Err(error) => {
                tracing::warn!(%error, "Judging an answer stopped");
                State::Failed.into()
            }
        };
        drop(send.send(verdict));
    });
    Ok(stream(&State::Making.into(), Some((rest, State::Failed.into()))))
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

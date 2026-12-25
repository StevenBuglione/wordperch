use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use wordperch_core::reading::shared::is_uuid;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Seen};
use wordperch_intelligence_api::rules::test_me::{Judged, Kept, Kind, Question, Round, round};
use wordperch_library_api::notes::Notes as _;
use wordperch_store::{Error, Store};

use super::Api;
use super::account::{Call, Private, Stop, finish, token};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::filling::{self, Asking, Owned, stream};
use super::support::{json, private};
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

fn look<S: Services>(store: &Store, reader: &str, book: &str) -> wordperch_store::Result<Look> {
    let (owned, seen) = store.read(|db| {
        let Some(edition) = S::LibraryNotes::edition_for(db, reader, book)? else {
            return Ok::<_, Error>((None, Seen::default()));
        };
        let owned = Owned {
            reader: reader.to_owned(),
            book: book.to_owned(),
            edition,
        };
        let seen = S::AiReturning::seen::<Ports<S>>(db, owned.whose())?;
        Ok((Some(owned), seen))
    })?;
    let edition = owned.as_ref().map_or("", |owned| owned.edition.as_str());
    let place = seen.stopped.as_ref().map(|stopped| &stopped.place);
    let place = place.map_or_else(String::new, |place| format!("{}\n{}", place.href, place.offset));
    let kept = Kept {
        told: seen.told.as_ref(),
        ask: seen.ask.as_ref(),
    };
    let round = round(&seen.limit, kept, seen.asks, &format!("{edition}\n{place}"));
    Ok(Look { round, seen, owned })
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await?;
    reader(api, token, display).await
}

async fn show<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    with_book_titled(api, &reader, &book).await?;
    let look = api.db(move |store| look::<S>(store, &reader.grant.id, &book)).await?;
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
    let look = api.db(move |store| look::<S>(store, &reader.grant.id, &book)).await?;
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
    if filling::known(api, &owned.reader, &answered.operation_id).await? {
        return Ok(stream(&Verdict::from(State::Failed), None));
    }
    let asking = Asking {
        choice,
        title,
        operation: answered.operation_id,
    };
    let (send, rest) = oneshot::channel();
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let verdict = match Box::pin(judging::judged(&api, &owned, &look.seen, &asking, said)).await {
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

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use wordperch_content::contents::Contents;
use wordperch_core::reading::shared::is_uuid;
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Seen};
use wordperch_intelligence_api::rules::numbers::Numbers;
use wordperch_intelligence_api::rules::returning::{Cited, Plain, Told};
use wordperch_library_api::notes::Notes as _;
use wordperch_reading_api::stats::{StatsCalls as _, Visits};
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, finish, token};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::filling::{self, Asking, Owned, stream};
use super::prepare::contents;
use super::support::{json, private};
use super::tv::lent;
use crate::{Ports, Services};

mod making;

pub(super) use making::State;

const LARGEST: usize = 512;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Show { book: String, display: bool },
    Ask { book: String, display: bool },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    operation_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Written {
    Unasked,
    Making,
    Ready,
    None,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
struct Place {
    href: String,
    offset: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(skip_serializing_if = "Option::is_none")]
    last_read_at: Option<i64>,
    minutes_read: i64,
    again: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<Place>,
    state: Written,
    plain: Plain,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_lines_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    told: Option<Told<Cited>>,
}

impl Page {
    fn new(visits: Visits, seen: &Seen, contents: Option<&Contents>) -> Self {
        let again = visits.finished || seen.whole;
        let place = seen.stopped.as_ref().map(|stopped| Place {
            href: stopped.place.href.clone(),
            offset: stopped.place.offset,
            chapter: stopped.chapter,
        });
        let told = seen.told.clone().filter(|_| !again);
        let plain = if again { Plain::default() } else { seen.plain.clone() };
        Self {
            last_read_at: visits.last,
            minutes_read: visits.minutes,
            again,
            place,
            state: match told {
                Some(_) => Written::Ready,
                None if seen.asks && !again => Written::Unasked,
                None => Written::None,
            },
            last_lines_title: contents.and_then(|contents| title_of(contents, plain.last_lines.as_ref()?)),
            plain,
            told,
        }
    }

    fn telling(self, told: Option<Told<Cited>>) -> Self {
        let told = self.told.or(told);
        let state = if told.is_some() {
            Written::Ready
        } else {
            Written::Failed
        };
        Self { state, told, ..self }
    }

    fn state(&self, state: Written) -> Self {
        Self { state, ..self.clone() }
    }
}

fn title_of(contents: &Contents, lines: &Cited) -> Option<String> {
    let start = usize::try_from(lines.spot.start).ok()?;
    Some(contents.at(&lines.spot.href, start)?.title.clone())
}

struct Look {
    page: Page,
    seen: Seen,
    owned: Option<Owned>,
    contents: Option<Arc<Contents>>,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, local) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let book = local.strip_prefix("books/")?.strip_suffix("/catch-up")?;
    let book = super::segment(book)?;
    match *method {
        Method::GET => Some(Route::Show { book, display }),
        Method::POST => Some(Route::Ask { book, display }),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Show { book, display } => show(api, &call.parts, book, display).await,
        Route::Ask { book, display } => ask(api, &mut call, book, display).await,
    };
    Ok(finish(Private::Before, result))
}

async fn look<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str) -> wordperch_store::Result<Look> {
    let (reader, book) = (reader.to_owned(), book.to_owned());
    let (visits, seen, owned) = api
        .db(move |store| {
            let (visits, seen, owned) = store.read(|db| {
                let visits = S::ReadingStats::visits(db, &reader, &book, now())?;
                let Some(edition) = S::LibraryNotes::edition_for(db, &reader, &book)? else {
                    return Ok::<_, Error>((visits, Seen::default(), None));
                };
                let owned = Owned { reader, book, edition };
                let seen = S::AiReturning::seen::<Ports<S>>(db, owned.whose())?;
                Ok((visits, seen, Some(owned)))
            })?;
            if let Some(owned) = owned.as_ref().filter(|_| seen.outdated) {
                store.write(|tx| S::AiReturning::forget(tx, owned.whose()))?;
            }
            Ok((visits, seen, owned))
        })
        .await?;
    let contents = match &owned {
        Some(owned) => contents::of_edition(api, &owned.edition).await,
        None => None,
    };
    let seen = seen.numbered(&Numbers::of(contents.as_deref()));
    Ok(Look {
        page: Page::new(visits, &seen, contents.as_deref()),
        seen,
        owned,
        contents,
    })
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = token(api, parts, display).await?;
    reader(api, token, display).await
}

async fn show<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    super::book::with_book(api, &reader, &book).await?;
    let look = look(api, &reader.grant.id, &book).await?;
    let mut reply = json(StatusCode::OK, &look.page);
    private(reply.headers_mut());
    Ok(reply)
}

async fn ask<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    super::ai::trust(api, &call.parts)?;
    let asked: Asked = call.json(LARGEST, "invalid_question").await.map_err(super::ai::again)?;
    if !is_uuid(&asked.operation_id) {
        return Err(Stop::Fail(Error::Failure("invalid_question")));
    }
    let reader = signed_in(api, &call.parts, display).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let Look { page, owned, .. } = look(api, &reader.grant.id, &book).await?;
    let Some(owned) = owned.filter(|_| page.state == Written::Unasked) else {
        return Ok(stream(&page, None));
    };
    let Some(choice) = filling::choice(api, &owned, making::TASK).await? else {
        return Ok(stream(&page.state(Written::None), None));
    };
    let operation = asked.operation_id;
    lent::begin(api, &reader, &operation, choice.gate().route.by_use).await?;
    let turn = making::turn(api, &owned);
    if matches!(turn, making::Turn::Ours(_)) && filling::known(api, &owned.reader, &operation).await? {
        return Ok(stream(&page.state(Written::Failed), None));
    }
    let (send, rest) = oneshot::channel();
    let (api, failed) = (Arc::clone(api), page.state(Written::Failed));
    tokio::spawn(async move {
        let ended = making::ended(
            &api,
            turn,
            &owned,
            Asking {
                choice,
                title,
                operation,
                tv: reader.device,
            },
        );
        let page = match Box::pin(ended).await {
            Ok(page) => page,
            Err(code) => {
                tracing::info!(code, "A catch-up was not written");
                failed
            }
        };
        drop(send.send(page));
    });
    let failed = page.state(Written::Failed);
    Ok(stream(&page.state(Written::Making), Some((rest, failed))))
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use tokio::io::AsyncWriteExt as _;
use tokio::sync::oneshot;
use wordperch_intelligence_api::assistant::models::{Form, ModelsCalls as _};
use wordperch_intelligence_api::gate::Route;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Whose};
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_intelligence_api::voice::Place;
use wordperch_store::{Error, Result};

use super::Api;
use super::account::Stop;
use super::ai::connected::choice_for;
use super::running;
use super::support::private;
use crate::hosts::{Choice, Gated, Runner};
use crate::{Ports, Services};

pub(super) const CHANGED: &str = "intelligence_conflict";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Owned {
    pub(super) reader: String,
    pub(super) book: String,
    pub(super) edition: String,
}

impl Owned {
    pub(super) fn whose(&self) -> Whose<'_> {
        Whose {
            reader: &self.reader,
            book: &self.book,
            edition: &self.edition,
        }
    }
}

pub(super) struct Asking<S: Services> {
    pub(super) choice: Choice<S>,
    pub(super) title: String,
    pub(super) operation: String,
    pub(super) tv: Option<String>,
}

struct Reading<'a, S: Services> {
    services: PhantomData<fn() -> S>,
    owned: &'a Owned,
    place: &'a Place,
    title: &'a str,
    tv: Option<&'a str>,
}

impl<S: Services> wordperch_intelligence_api::gate::Library<wordperch_store::Sqlite> for Reading<'_, S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async { Ok(self.title.to_owned()) })
    }

    fn evidence(&self, db: &Connection, route: &Route) -> Result<()> {
        super::tv::lent::lent::<S>(db, self.tv, route.by_use)?;
        if S::AiReturning::allows::<Ports<S>>(db, self.owned.whose(), self.place)? {
            Ok(())
        } else {
            Err(Error::Failure(CHANGED))
        }
    }
}

pub(super) async fn choice<S: Services>(
    api: &Arc<Api<S>>,
    owned: &Owned,
    task: &'static str,
) -> std::result::Result<Option<Choice<S>>, Stop> {
    let wanted = choice_for(api, &owned.reader, Some(&owned.book), task, None).await?;
    let routes = running::routes_for(api, &owned.reader).await?;
    let owned = owned.clone();
    let found = api
        .db(move |store| {
            store.read(|db| {
                let (reader, book) = (&owned.reader, Some(owned.book.as_str()));
                S::AiModels::resolve(db, reader, book, task, wanted.as_deref(), &routes)
            })
        })
        .await;
    match found {
        Err(Error::Failure(code)) => {
            tracing::info!(code, task, "No AI can write this");
            Ok(None)
        }
        found => Ok(found?),
    }
}

pub(super) async fn known<S: Services>(api: &Arc<Api<S>>, reader: &str, operation: &str) -> Result<bool> {
    let tasks = Arc::clone(api.threads()?.tasks());
    let (reader, operation) = (reader.to_owned(), operation.to_owned());
    api.db(move |_| wordperch_intelligence_api::tasks::store::Tasks::get(&*tasks, &reader, &operation))
        .await
        .map(|task| task.is_some())
}

pub(super) async fn filled<S: Services>(
    api: &Arc<Api<S>>,
    owned: &Owned,
    place: &Place,
    asking: &Asking<S>,
    form: Form,
) -> Result<Value> {
    let tasks = Arc::clone(api.threads()?.tasks());
    let reading = Reading::<'_, S> {
        services: PhantomData,
        owned,
        place,
        title: &asking.title,
        tv: asking.tv.as_deref(),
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
    Ok(S::AiModels::run_form::<Ports<S>>(&runner, &asking.choice, form)
        .await?
        .answer)
}

fn line<L: Serialize>(page: &L) -> Vec<u8> {
    let mut line = serde_json::to_vec(page).unwrap_or_default();
    line.push(b'\n');
    line
}

pub(super) fn stream<L: Serialize + Send + 'static>(first: &L, rest: Option<(oneshot::Receiver<L>, L)>) -> Response {
    let (mut writer, out) = tokio::io::duplex(64 * 1024);
    let begun = line(first);
    tokio::spawn(async move {
        if writer.write_all(&begun).await.is_err() || writer.flush().await.is_err() {
            return;
        }
        let Some((rest, failed)) = rest else { return };
        let last = rest.await.unwrap_or(failed);
        drop(writer.write_all(&line(&last)).await);
        drop(writer.flush().await);
    });
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(out));
    let mut reply = (StatusCode::OK, body).into_response();
    let lines = HeaderValue::from_static("application/x-ndjson");
    reply.headers_mut().insert(header::CONTENT_TYPE, lines);
    private(reply.headers_mut());
    reply
}

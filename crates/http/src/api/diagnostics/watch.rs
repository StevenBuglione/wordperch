use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use wordperch_signals::event::{Request as Served, Seen};
use wordperch_signals::{Development, Label, Trace, hub};

use super::super::Api;
use super::super::sign_in::READER_COOKIE;
use super::super::support::{cookie, query};
use super::who;
use crate::Services;

const DISPLAY_COOKIE: &str = "wordperch-display";
const REMEMBERED: Duration = Duration::from_secs(30);
const PEOPLE: usize = 1_000;

type Known = (Option<String>, Instant);

#[derive(Default)]
pub(super) struct People(Mutex<HashMap<[u8; 32], Known>>);

impl std::fmt::Debug for People {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("People")
    }
}

impl People {
    fn known(&self, digest: &[u8; 32]) -> Option<Known> {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.get(digest).filter(|(_, at)| at.elapsed() < REMEMBERED).cloned()
    }

    fn keep(&self, digest: [u8; 32], reader: Option<String>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if held.len() >= PEOPLE {
            held.clear();
        }
        held.insert(digest, (reader, Instant::now()));
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::api) struct Waited(pub(in crate::api) Duration);

struct Session {
    token: String,
    display: bool,
}

fn session(request: &Request) -> Option<Session> {
    if !hub::developing() {
        return None;
    }
    let headers = request.headers();
    let display = cookie(headers, DISPLAY_COOKIE).filter(|_| request.uri().path().contains("/display/"));
    Some(Session {
        display: display.is_some(),
        token: display.or_else(|| cookie(headers, READER_COOKIE))?.to_owned(),
    })
}

async fn developing<S: Services>(api: &Arc<Api<S>>, session: Session) -> Option<Development> {
    let Session { token, display } = session;
    let digest = wordperch_crypto::tokens::verifier(&token);
    let reader = if let Some((known, _)) = api.diagnostics.people.known(&digest) {
        known
    } else {
        let found = who(api, token, display).await.ok().map(|grant| grant.id);
        api.diagnostics.people.keep(digest, found.clone());
        found
    }?;
    hub::development(&reader)
}

const fn method(method: &Method) -> Label {
    Label::new(match *method {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::DELETE => "DELETE",
        Method::PATCH => "PATCH",
        Method::HEAD => "HEAD",
        Method::OPTIONS => "OPTIONS",
        _ => "_OTHER",
    })
}

fn searched(request: &Request) -> Option<String> {
    ["q", "query"].iter().find_map(|name| query(request.uri(), name))
}

pub(crate) async fn watched<S: Services, F: Future<Output = Response>>(
    api: &Arc<Api<S>>,
    request: Request,
    answer: impl FnOnce(Request) -> F,
) -> Response {
    let started = Instant::now();
    let sent = request
        .headers()
        .get("traceparent")
        .and_then(|value| value.to_str().ok());
    let trace = Trace::from_header(sent);
    let method = method(request.method());
    let route = api.diagnostics.names.of(request.uri().path());
    let detail = session(&request).map(|session| (session, request.uri().path().to_owned(), searched(&request)));
    let detail = match detail {
        Some((session, path, searched)) => developing(api, session).await.map(|development| {
            trace.develop(development);
            (path, searched)
        }),
        None => None,
    };
    let reply = trace.clone().scope(answer(request)).await;
    let waited = reply
        .extensions()
        .get::<Waited>()
        .map_or(Duration::ZERO, |waited| waited.0);
    let served = Served {
        trace: &trace,
        method,
        route: route.name(),
        status: reply.status().as_u16(),
        took: started.elapsed().saturating_sub(waited),
    };
    route.answered(served.status, served.took);
    if served.troubled() || hub::exporting() {
        wordperch_signals::send(served);
    }
    if let Some((path, searched)) = detail
        && let Some(development) = trace.development()
    {
        wordperch_signals::send(Seen {
            request: served,
            development,
            path: &path,
            searched: searched.as_deref(),
        });
    }
    reply
}

mod keep;
mod mine;
mod reports;
mod routes;
mod server;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
mod watch;
mod work;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, header};
use axum::response::Response;
use wordperch_accounts_api::reader::{Grant, Reader as _};
use wordperch_store::now;
use wordperch_telemetry_api::Records;

use super::account::{Call, Private, Stop, finish};
use super::signed_in::person;
use super::support::private;
use super::{Api, limit};
use crate::Services;
pub(super) use keep::spawn;
pub(in crate::api) use watch::Waited;
pub(crate) use watch::watched;
pub(super) use work::{job, round};

const BATCHES_A_MINUTE: u32 = 6;
const DEVICES: usize = 10_000;
const NO_PROBLEM: i64 = 0;

#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Mine,
    DeleteMine,
    Report { display: bool },
    Develop,
    EndDevelopment,
    MyFile,
    Server,
    DeleteServer,
    Problem(i64),
    ServerFile,
    Collector,
    RemoveCollector,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    Some(match (method, local) {
        (&Method::GET, "me/diagnostics") => Route::Mine,
        (&Method::DELETE, "me/diagnostics") => Route::DeleteMine,
        (&Method::POST, "me/diagnostics/reports") => Route::Report { display: false },
        (&Method::POST, "display/me/diagnostics/reports") => Route::Report { display: true },
        (&Method::PUT, "me/diagnostics/development") => Route::Develop,
        (&Method::DELETE, "me/diagnostics/development") => Route::EndDevelopment,
        (&Method::GET, "me/diagnostics/file") => Route::MyFile,
        (&Method::GET, "admin/diagnostics") => Route::Server,
        (&Method::DELETE, "admin/diagnostics") => Route::DeleteServer,
        (&Method::GET, "admin/diagnostics/file") => Route::ServerFile,
        (&Method::PUT, "admin/diagnostics/collector") => Route::Collector,
        (&Method::DELETE, "admin/diagnostics/collector") => Route::RemoveCollector,
        (&Method::GET, _) => Route::Problem(one_problem(local)?),
        _ => return None,
    })
}

fn one_problem(local: &str) -> Option<i64> {
    let id = local.strip_prefix("admin/diagnostics/problems/")?;
    (!id.is_empty() && !id.contains('/')).then(|| id.parse().unwrap_or(NO_PROBLEM))
}

#[derive(Debug)]
pub(super) struct State<R> {
    records: OnceLock<Option<Arc<R>>>,
    names: routes::Names,
    devices: Mutex<HashMap<String, limit::Bucket>>,
    people: watch::People,
    sending: keep::Sending,
}

impl<R: Records> State<R> {
    pub(super) fn new(base: &str) -> Self {
        Self {
            records: OnceLock::new(),
            names: routes::Names::new(base),
            devices: Mutex::default(),
            people: watch::People::default(),
            sending: keep::Sending::default(),
        }
    }

    fn spend(&self, device: &str) -> limit::Spend {
        let mut devices = self.devices.lock().unwrap_or_else(PoisonError::into_inner);
        if devices.len() >= DEVICES && !devices.contains_key(device) {
            devices.clear();
        }
        devices
            .entry(device.to_owned())
            .or_insert_with(|| limit::Bucket::new(BATCHES_A_MINUTE, 60))
            .spend()
    }
}

impl<S: Services> Api<S> {
    fn records(&self) -> Result<Arc<S::TelemetryRecords>, wordperch_store::Error> {
        self.diagnostics
            .records
            .get_or_init(|| {
                S::TelemetryRecords::open(&self.config.state, &self.config.upkeep.version)
                    .map(Arc::new)
                    .inspect_err(|error| tracing::error!(%error, "the diagnostics file can't be opened"))
                    .ok()
            })
            .clone()
            .ok_or(wordperch_store::Error::Failure("diagnostics_unavailable"))
    }
}

async fn who<S: Services>(api: &Arc<Api<S>>, token: String, display: bool) -> wordperch_store::Result<Grant> {
    api.db(move |store| {
        if display {
            S::AccountsReader::signed_in(store, Some(&token), true, now())
        } else {
            store.read(|db| person::<S>(db, &token, now()))
        }
    })
    .await
}

fn unreadable<E: std::fmt::Display>(error: &E) -> wordperch_store::Error {
    tracing::error!(%error, "the diagnostics file can't be used");
    wordperch_store::Error::Failure("diagnostics_unavailable")
}

fn file(bytes: Vec<u8>) -> Response {
    let mut reply = Response::new(Body::from(bytes));
    let headers = reply.headers_mut();
    private(headers);
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/gzip"));
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"wordperch-diagnostics.jsonl.gz\""),
    );
    reply
}

fn packed<R: Records>(
    records: &R,
    content_of: Option<&str>,
    only: Option<&str>,
) -> Result<Vec<u8>, wordperch_store::Error> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    records
        .file(content_of, only, &mut out)
        .map_err(|error| unreadable(&error))?;
    out.finish().map_err(|error| unreadable(&error))
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result: Result<Response, Stop> = match route {
        Route::Mine => mine::shown(api, &call.parts).await,
        Route::DeleteMine => mine::delete(api, &call.parts).await,
        Route::Report { display } => reports::take(api, &mut call, display).await,
        Route::Develop => mine::develop(api, &call.parts).await,
        Route::EndDevelopment => mine::end(api, &call.parts).await,
        Route::MyFile => mine::file(api, &call.parts).await,
        Route::Server => server::shown(api, &call.parts).await,
        Route::DeleteServer => server::delete(api, &call.parts).await,
        Route::Problem(id) => server::problem(api, &call.parts, id).await,
        Route::ServerFile => server::file(api).await,
        Route::Collector => server::collect(api, &mut call).await,
        Route::RemoveCollector => server::stop(api, &call.parts).await,
    };
    Ok(finish(Private::After, result))
}

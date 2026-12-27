mod admin;
mod curated;
mod live;
mod page;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::home::books::Books as _;
use wordperch_library_api::home::editions::Editions as _;

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use wordperch_core::language::Language;
use wordperch_library_api::catalog::query::Shown;
use wordperch_library_api::home::books::{Book, Every};
use wordperch_library_api::home::date::Date;
use wordperch_library_api::home::shelves;
use wordperch_library_provider_api::AgeLimit;

use super::account::{Call, Private, finish};
use super::{Api, diagnostics};
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Reader,
    Display,
    Admin,
    AdminChange,
    AddDate,
    ChangeDate(String),
    RemoveDate(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "home") => Some(Route::Reader),
        (&Method::GET, "display/home") => Some(Route::Display),
        (&Method::GET, "admin/home") => Some(Route::Admin),
        (&Method::PUT, "admin/home") => Some(Route::AdminChange),
        (&Method::POST, "admin/home/dates") => Some(Route::AddDate),
        (&Method::PUT | &Method::DELETE, path) => {
            let id = super::segment(path.strip_prefix("admin/home/dates/")?)?;
            Some(match *method {
                Method::PUT => Route::ChangeDate(id),
                _ => Route::RemoveDate(id),
            })
        }
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Reader => (Private::Before, page::home(api, &call.parts, false).await),
        Route::Display => (Private::Before, page::home(api, &call.parts, true).await),
        Route::Admin => (Private::After, admin::view(api, &call.parts).await),
        Route::AdminChange => (Private::After, admin::change(api, &mut call).await),
        Route::AddDate => (Private::After, admin::add_date(api, &mut call).await),
        Route::ChangeDate(id) => (Private::After, admin::change_date(api, &mut call, id).await),
        Route::RemoveDate(id) => (Private::After, admin::remove_date(api, &call.parts, id).await),
    };
    Ok(finish(private, result))
}

#[derive(Debug)]
pub(super) struct BookSet {
    by_id: HashMap<String, Book>,
    books: Vec<shelves::Book>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Inputs {
    catalog: u64,
    libraries: Vec<String>,
    age: Option<(i32, bool)>,
    shown: Shown,
    day: Date,
    hour: i64,
    wpm: Option<i64>,
    history: shelves::History,
    themes: Vec<shelves::Theme>,
    language: Language,
    missing_notes: bool,
}

type SetKey = (Vec<String>, Option<(i32, bool)>, Shown);

type Curated = Arc<Vec<(shelves::Row, Vec<Book>)>>;

#[derive(Debug, Default)]
pub(super) struct State {
    version: AtomicU64,
    every: Mutex<Option<(u64, Arc<Every>)>>,
    sets: Mutex<HashMap<SetKey, (u64, Arc<BookSet>)>>,
    curated: Mutex<HashMap<String, (Inputs, Curated)>>,
    reopened: tokio::sync::Notify,
}

impl State {
    pub(super) fn catalog_changed(&self) {
        self.version.fetch_add(1, Ordering::AcqRel);
    }

    fn replace_every(&self, was: u64, books: Arc<Every>) {
        let mut every = lock(&self.every);
        let now = self.version.fetch_add(1, Ordering::AcqRel);
        if now == was {
            *every = Some((was + 1, books));
        }
    }

    pub(super) fn libraries_changed(&self) {
        self.catalog_changed();
        self.reopened.notify_one();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn age_key(age: Option<AgeLimit>) -> Option<(i32, bool)> {
    age.map(|a| (a.rating, a.include_unrated))
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let soon = Duration::from_secs(30);
        let mut wait = soon;
        loop {
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = api.home.reopened.notified() => {
                    wait = soon;
                    continue;
                }
            }
            let serves = api.serves_books().await;
            if serves && let Err(error) = diagnostics::round("home_edition", run(&api)).await {
                tracing::warn!(error = %error, "Home edition");
            }
            wait = if serves { Duration::from_hours(1) } else { soon };
        }
    });
}

pub(super) async fn catalog_refreshed<S: Services>(api: &Arc<Api<S>>) {
    let state = Arc::clone(api);
    let read = api
        .db(move |store| {
            let was = state.home.version.load(Ordering::Acquire);
            if lock(&state.home.every).is_none() {
                return Ok(None);
            }
            store.read(|db| Ok(Some((was, Arc::new(Every::new(S::LibraryHomeBooks::every_book(db)?))))))
        })
        .await;
    match read {
        Ok(Some((was, books))) => api.home.replace_every(was, books),
        Ok(None) | Err(_) => api.home.catalog_changed(),
    }
}

fn first_library<S: Services>(db: &rusqlite::Connection) -> wordperch_store::Result<String> {
    Ok(S::AccountsReader::active_connection(db)?.unwrap_or_else(|| wordperch_folders_api::NATIVE.to_owned()))
}

pub(in crate::api) async fn run<S: Services>(api: &Arc<Api<S>>) -> wordperch_store::Result<()> {
    api.db(|store| {
        store.write(|tx| {
            let connection = first_library::<S>(tx)?;
            let now = wordperch_store::now();
            S::LibraryHomeEditions::run(tx, &connection, S::LibraryHomeEditions::today(now), now)
        })
    })
    .await
}

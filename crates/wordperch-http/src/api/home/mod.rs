//! Home (Kotlin `Library.readerHome` and `displayHome`, `library/HomeRoutes.kt` and the `home-editions` runner,
//! #99): a reader's or a TV's Home, the owner's Home controls and the hourly household edition.
//!
//! Rust answers Home once the reader's catalogue is ready and they ask for no search; a search and a catalogue that
//! isn't ready (Kotlin lists the books live from Kavita) are Kotlin's. Local models and presenting on a display are
//! retired (D4, #271, slices S5f and S5h), so Home never asks a model, the owner's controls are always Rust's, and a
//! TV's `presentation` is always null, whatever rows a database still holds. Days fall in the server's own zone
//! (`java::system_offset`).

mod admin;
mod curated;
mod page;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use wordperch_library::home::books::Book;
use wordperch_library::home::date::Date;
use wordperch_library::home::{editions, shelves};
use wordperch_library_protocol::AgeLimit;

use super::Api;
use super::account::{Call, Private, finish};

/// One Home route, by method and path.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Reader,
    Display,
    Admin,
    AdminChange,
    AddDate,
    RemoveDate(String),
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "home") => Some(Route::Reader),
        (&Method::GET, "display/home") => Some(Route::Display),
        (&Method::GET, "admin/home") => Some(Route::Admin),
        (&Method::PUT, "admin/home") => Some(Route::AdminChange),
        (&Method::POST, "admin/home/dates") => Some(Route::AddDate),
        (&Method::DELETE, path) => Some(Route::RemoveDate(super::segment(
            path.strip_prefix("admin/home/dates/")?,
        )?)),
        _ => None,
    }
}

pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Reader => (Private::Before, page::home(api, &call.parts, false).await),
        Route::Display => (Private::Before, page::home(api, &call.parts, true).await),
        Route::Admin => (Private::After, admin::view(api, &call.parts).await),
        Route::AdminChange => (Private::After, admin::change(api, &mut call).await),
        Route::AddDate => (Private::After, admin::add_date(api, &mut call).await),
        Route::RemoveDate(id) => (Private::After, admin::remove_date(api, &call.parts, id).await),
    };
    finish(call, private, result)
}

/// The books a reader may see, as Home's rules read them (`homeBooks`), with their catalogue rows by ID.
#[derive(Debug)]
pub(super) struct BookSet {
    by_id: HashMap<String, Book>,
    books: Vec<shelves::Book>,
}

/// What a reader's curated rows were worked out from (`CuratedInputs`); sets compare without their order, as
/// Kotlin's do.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Inputs {
    catalog: u64,
    libraries: Vec<String>,
    age: Option<(i32, bool)>,
    day: Date,
    hour: i64,
    wpm: Option<i64>,
    history: shelves::History,
    themes: Vec<shelves::Theme>,
    missing_notes: bool,
}

/// A reader's libraries, A to Z, and their age limit.
type SetKey = (Vec<String>, Option<(i32, bool)>);

type Curated = Arc<Vec<(shelves::Row, Vec<Book>)>>;

/// Home's memory (`Catalog.version` with `everyBook`, `homeBookSets` and `curatedRows`): each kept for one version of
/// the catalogue. Rust counts the versions: every catalogue write is its own while it runs the syncs; while Kotlin
/// does, nothing is kept.
#[derive(Debug, Default)]
pub(super) struct State {
    version: AtomicU64,
    every: Mutex<Option<(u64, Arc<Vec<Book>>)>>,
    sets: Mutex<HashMap<SetKey, (u64, Arc<BookSet>)>>,
    curated: Mutex<HashMap<String, (Inputs, Curated)>>,
    /// The libraries were opened again: the build starts over, as a new Kotlin `Library` starts its own.
    reopened: tokio::sync::Notify,
}

impl State {
    /// The catalogue changed (Kotlin's `catalog` invalidation): what Home built from it is stale.
    pub(super) fn catalog_changed(&self) {
        self.version.fetch_add(1, Ordering::AcqRel);
    }

    /// The libraries changed (Kotlin's `library` invalidation, which opens every library again): the catalogue is
    /// stale, and the edition is built 30 seconds later, as a reopened library's builder does.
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

/// Builds the household edition soon after start, then every hour (`HomeEditions.start`), and again 30 seconds
/// after the libraries are opened again: the Kotlin child's `home-editions` runner is off.
pub(super) fn spawn(api: &Arc<Api>) {
    let api = api.clone();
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
            wait = if api.serves_library().await {
                if let Err(error) = run(&api).await {
                    tracing::warn!(error = %error, "Home edition");
                }
                Duration::from_hours(1)
            } else {
                soon
            };
        }
    });
}

async fn run(api: &Arc<Api>) -> wordperch_accounts::Result<()> {
    api.db(|store| {
        store.write(|tx| {
            let Some(connection) = wordperch_accounts::reader::active_connection(tx)? else {
                return Ok(());
            };
            let now = wordperch_accounts::now();
            editions::run(tx, &connection, editions::today(now), now)
        })
    })
    .await
}

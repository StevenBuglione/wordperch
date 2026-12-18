//! What a model call about one book runs with (M8 slice 7b, part 2): the account routes readers may use now, the
//! task store, and the reader's library as the gate checks it (Kotlin `runLocal`'s `withBook` and evidence).
//!
//! These run only while Rust answers Intelligence's routes (`WORDPERCH_RUST_INTELLIGENCE`, on by default since S9,
//! no local model), and then this process is the one that runs models: the Kotlin child has `intelligence-runs`.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::scope::Scope;
use wordperch_intelligence::assistant;
use wordperch_intelligence::gate::{self, Gated};
use wordperch_intelligence::providers::routes::AccountRoute;
use wordperch_intelligence::tasks::store::{Handle, Link, Tasks};

use super::Api;
use super::account::Stop;
use super::book::with_book_titled;
use super::catalog::Reader;

/// Whether this process runs models where it answers (`intelligence-runs`): always, since Rust answers a model's
/// routes only with Intelligence on, and the Kotlin child then has `intelligence-runs` (S9).
pub(super) const RUNS: bool = true;

/// The account routes readers may use now (`AccountRoutes.routes`): none unless a reader may have an account at all,
/// so a server without one never builds them.
pub(super) async fn routes(api: &Arc<Api>) -> std::result::Result<Vec<Arc<AccountRoute>>, Stop> {
    if !super::ai::accounts_possible(api).await {
        return Ok(Vec::new());
    }
    let accounts = super::ai_accounts::accounts(api).await?;
    Ok(api.db(move |_| accounts.routes()).await?)
}

/// The routes `reader` may pick (`routesFor`): ChatGPT through Codex only for the operator.
pub(super) async fn routes_for(api: &Arc<Api>, reader: &str) -> std::result::Result<Vec<Arc<AccountRoute>>, Stop> {
    let mut routes = routes(api).await?;
    routes.retain(|r| (r.entry.not_for)(reader).is_none());
    Ok(routes)
}

/// The task store the calls run in.
pub(super) fn tasks(api: &Arc<Api>) -> std::result::Result<Arc<Tasks>, Stop> {
    Ok(Arc::clone(api.threads()?.tasks()))
}

/// The reader's library for one call about `book`: the book opened again just before sending, and the reader's
/// scope in it still the one the answer is made from (`checkScope`, `note` included).
pub(super) struct Calls {
    pub(super) api: Arc<Api>,
    pub(super) reader: Reader,
    pub(super) book: String,
    pub(super) edition: String,
    pub(super) scope: Arc<Scope>,
    pub(super) note: Option<String>,
}

impl Calls {
    /// The gate for one call: within `current` when the caller runs a task, or a task of its own joining `link`.
    pub(super) fn gated<'a>(
        &'a self,
        tasks: &'a Arc<Tasks>,
        current: Option<&'a Arc<Handle>>,
        link: Option<&'a Link>,
    ) -> Gated<'a> {
        Gated {
            tasks,
            current,
            link,
            library: self,
            runs: RUNS,
        }
    }

    /// The runner for this reader and book.
    pub(super) fn runner<'a>(&'a self, gated: Gated<'a>) -> assistant::models::Runner<'a> {
        assistant::models::Runner {
            gated,
            reader: &self.reader.grant.id,
            book: &self.book,
        }
    }
}

impl gate::Library for Calls {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async move { with_book_titled(&self.api, &self.reader, book).await.map_err(error) })
    }

    fn evidence(&self, db: &Connection) -> Result<()> {
        assistant::check_scope(
            db,
            &self.reader.grant.id,
            &self.book,
            &self.edition,
            &self.scope,
            self.note.as_deref(),
        )
    }
}

/// A route's stop as a call's failure.
pub(super) fn error(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) => error,
        Stop::Library(code) => Error::Failure(code),
        _ => Error::Failure(assistant::KOTLIN_ANSWERS),
    }
}

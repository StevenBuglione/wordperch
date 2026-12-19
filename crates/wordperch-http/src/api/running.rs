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

pub(super) const RUNS: bool = true;

pub(super) async fn routes(api: &Arc<Api>) -> std::result::Result<Vec<Arc<AccountRoute>>, Stop> {
    if !super::ai::accounts_possible(api).await {
        return Ok(Vec::new());
    }
    let accounts = super::ai_accounts::accounts(api).await?;
    Ok(api.db(move |_| accounts.routes()).await?)
}

pub(super) async fn routes_for(api: &Arc<Api>, reader: &str) -> std::result::Result<Vec<Arc<AccountRoute>>, Stop> {
    let mut routes = routes(api).await?;
    routes.retain(|r| (r.entry.not_for)(reader).is_none());
    Ok(routes)
}

pub(super) fn tasks(api: &Arc<Api>) -> std::result::Result<Arc<Tasks>, Stop> {
    Ok(Arc::clone(api.threads()?.tasks()))
}

pub(super) struct Calls {
    pub(super) api: Arc<Api>,
    pub(super) reader: Reader,
    pub(super) book: String,
    pub(super) edition: String,
    pub(super) scope: Arc<Scope>,
    pub(super) note: Option<String>,
}

impl Calls {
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

pub(super) fn error(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) => error,
        Stop::Library(code) => Error::Failure(code),
        Stop::Reply(_) => Error::Internal("a book check answered for itself"),
    }
}

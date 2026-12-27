use crate::hosts::{AccountRoute, Gated, Handle, Tasks};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use wordperch_intelligence_api::assistant::asking::AskingCalls as _;
use wordperch_intelligence_api::gate::Route;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_providers_api::accounts::Accounts as _;
use wordperch_providers_api::routes::AccountRoute as _;

use rusqlite::Connection;
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::tasks::store::Link;

use wordperch_store::{Error, Result};

use super::Api;
use super::account::Stop;
use super::book::with_book_titled;
use super::catalog::Reader;
use crate::Ports;
use crate::Services;

pub(super) const RUNS: bool = true;

pub(super) async fn routes<S: Services>(api: &Arc<Api<S>>) -> std::result::Result<Vec<Arc<AccountRoute<S>>>, Stop> {
    if !super::ai::accounts_possible(api).await {
        return Ok(Vec::new());
    }
    let accounts = super::ai_accounts::accounts(api).await?;
    Ok(api.db(move |_| accounts.routes()).await?)
}

pub(super) async fn routes_for<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
) -> std::result::Result<Vec<Arc<AccountRoute<S>>>, Stop> {
    let mut routes = routes(api).await?;
    routes.retain(|r| (r.entry().not_for)(reader).is_none());
    Ok(routes)
}

pub(super) fn tasks<S: Services>(api: &Arc<Api<S>>) -> std::result::Result<Arc<Tasks<S>>, Stop> {
    Ok(Arc::clone(api.threads()?.tasks()))
}

pub(super) struct Calls<S: Services> {
    pub(super) api: Arc<Api<S>>,
    pub(super) reader: Reader,
    pub(super) book: String,
    pub(super) edition: String,
    pub(super) scope: Arc<Scope>,
    pub(super) note: Option<String>,
}

impl<S: Services> Calls<S> {
    pub(super) fn gated<'a>(
        &'a self,
        tasks: &'a Arc<Tasks<S>>,
        current: Option<&'a Arc<Handle<S>>>,
        link: Option<&'a Link>,
    ) -> Gated<'a, S> {
        Gated::<'a, S> {
            tasks,
            current,
            link,
            library: self,
            runs: RUNS,
        }
    }

    pub(super) fn runner<'a>(&'a self, gated: Gated<'a, S>) -> crate::hosts::Runner<'a, S> {
        crate::hosts::Runner::<'a, S> {
            gated,
            reader: &self.reader.grant.id,
            book: Some(&self.book),
        }
    }
}

impl<S: Services> wordperch_intelligence_api::gate::Library<wordperch_store::Sqlite> for Calls<S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async move { with_book_titled(&self.api, &self.reader, book).await.map_err(error) })
    }

    fn evidence(&self, db: &Connection, route: &Route) -> Result<()> {
        super::tv::lent::lent::<S>(db, self.reader.device.as_deref(), route.by_use)?;
        S::AiAsking::check_scope::<Ports<S>>(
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

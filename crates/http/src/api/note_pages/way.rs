use std::sync::Arc;

use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::reader::Grant;
use wordperch_contract::types::{
    NoteAuthor, NoteRuleInput, NoteTrialKept, NoteTrialRequest, NotebookLayoutInput, NotebookWay,
};
use wordperch_core::reading::shared::is_uuid;
use wordperch_notebook_api::{Eyes, Goal, Keeper, Notebook as _, RuleWish};
use wordperch_store::{Error, Result as Stored, now_millis};

use super::super::Api;
use super::super::account::{Call, Stop, id_in, ok, personal, token};
use super::super::ai::reply;
use super::super::ai::space::ai_on;
use super::super::book::with_book;
use super::super::catalog::reader;
use super::super::support::private_json;
use super::super::tidying::trial::by_hand;
use crate::{Ports, Services};

const SMALL: usize = 4_000;
const INVALID: Error = Error::Failure("invalid_notebook");

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    Read,
    Layout,
    Add,
    Change(String),
    Remove(String),
    Try,
    Leave,
    Keep,
}

impl Route {
    pub(super) const fn writes(&self) -> bool {
        !matches!(self, Self::Read)
    }
}

pub(super) fn route(method: &Method, rest: &str) -> Option<Route> {
    match (method, rest) {
        (&Method::GET, "") => Some(Route::Read),
        (&Method::PUT, "") => Some(Route::Layout),
        (&Method::POST, "/rules") => Some(Route::Add),
        (&Method::POST, "/trial") => Some(Route::Try),
        (&Method::DELETE, "/trial") => Some(Route::Leave),
        (&Method::POST, "/trial/keep") => Some(Route::Keep),
        _ => {
            let rule = super::super::segment(rest.strip_prefix("/rules/")?)?;
            match *method {
                Method::PUT => Some(Route::Change(rule)),
                Method::DELETE => Some(Route::Remove(rule)),
                _ => None,
            }
        }
    }
}

pub(super) async fn answered<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: &Route) -> Result<Response, Stop> {
    match route {
        Route::Read => {
            let on = api.config.intelligence.tidying;
            let read = move |db: &Connection, grant: &Grant, _: i64| told::<S>(db, on, &grant.id);
            Ok(ok(&personal(api, &call.parts, false, false, read).await?))
        }
        Route::Layout => {
            let input: NotebookLayoutInput = call.json(SMALL, "invalid_notebook").await?;
            let write = move |db: &Connection, reader: &str| {
                S::Notebook::choose_layout(db, reader, &input.layout, now_millis())
            };
            changed(api, &call.parts, StatusCode::OK, write).await
        }
        Route::Add => {
            let wish = wish(api, call).await?;
            let write = move |db: &Connection, reader: &str| {
                S::Notebook::add_rule::<Ports<S>>(db, reader, &wish, now_millis()).map(|_| ())
            };
            changed(api, &call.parts, StatusCode::CREATED, write).await
        }
        Route::Change(rule) => {
            let (rule, wish) = (rule.clone(), wish(api, call).await?);
            let write = move |db: &Connection, reader: &str| {
                S::Notebook::change_rule::<Ports<S>>(db, reader, &rule, &wish, now_millis())
            };
            changed(api, &call.parts, StatusCode::OK, write).await
        }
        Route::Remove(rule) => {
            let rule = rule.clone();
            let write = move |db: &Connection, reader: &str| S::Notebook::remove_rule(db, reader, &rule);
            changed(api, &call.parts, StatusCode::OK, write).await
        }
        Route::Try => tried(api, call).await,
        Route::Leave => changed(api, &call.parts, StatusCode::OK, S::Notebook::leave_trial).await,
        Route::Keep => keep(api, &call.parts).await,
    }
}

fn told<S: Services>(db: &Connection, on: bool, reader: &str) -> Stored<NotebookWay> {
    let mut way = S::Notebook::way::<Ports<S>>(db, reader, Eyes::Reader)?;
    let book = way.page.as_ref().and_then(|page| page.page.book.as_deref());
    let ready = match book.filter(|_| on) {
        Some(book) => ai_on::<S>(db, reader, book)?,
        None => false,
    };
    way.can_try = ready.then_some(true);
    Ok(way)
}

async fn changed<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    done: StatusCode,
    write: impl FnOnce(&Connection, &str) -> Stored<()> + Send + 'static,
) -> Result<Response, Stop> {
    let on = api.config.intelligence.tidying;
    let work = move |db: &Connection, grant: &Grant, _: i64| {
        write(db, &grant.id)?;
        told::<S>(db, on, &grant.id)
    };
    Ok(private_json(done, &personal(api, parts, false, true, work).await?))
}

async fn wish<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<RuleWish, Stop> {
    let input: NoteRuleInput = call.json(SMALL, "invalid_notebook").await?;
    if let Some(book) = &input.book {
        id_in(book, 1..=64, "book_not_found")?;
        let token = token(api, &call.parts, false).await?;
        with_book(api, &reader(api, token, false).await?, book).await?;
    }
    Ok(RuleWish {
        id: input.id,
        words: input.words,
        book: input.book,
        by: NoteAuthor::Reader,
        instead_of: None,
    })
}

async fn tried<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let input: NoteTrialRequest = call.json(SMALL, "invalid_notebook").await?;
    let goal = match (input.rule, input.layout) {
        (Some(rule), None) => Goal::Rule(rule),
        (None, Some(layout)) => Goal::Layout(layout),
        _ => return Err(Stop::Fail(INVALID)),
    };
    if !is_uuid(&input.operation_id) {
        return Err(Stop::Fail(INVALID));
    }
    let token = token(api, &call.parts, false).await?;
    let grant = reader(api, token, false).await?;
    let task = by_hand(api, &grant.grant.id, input.page, goal, input.operation_id).await?;
    Ok(reply(&task))
}

async fn keep<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let on = api.config.intelligence.tidying;
    let work = move |db: &Connection, grant: &Grant, _: i64| {
        let applied = S::Notebook::keep_trial::<Ports<S>>(db, &grant.id, Keeper::Reader, now_millis())?;
        Ok((grant.id.clone(), applied, told::<S>(db, on, &grant.id)?))
    };
    let (reader, applied, way) = personal(api, parts, false, true, work).await?;
    let change = applied.map(|applied| applied.change);
    if let Some(change) = &change {
        let pages = change.pages.iter().map(|at| (at.page.clone(), at.revision));
        api.pages_changed(&reader, Some(&change.id), pages.collect());
    }
    Ok(ok(&NoteTrialKept {
        way,
        change: change.map(|change| change.id),
    }))
}

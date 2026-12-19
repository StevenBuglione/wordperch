use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::home::admin::Admin as _;
use wordperch_library_api::home::editions::Editions as _;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_library_api::home::admin::{Change, DateInput};
use wordperch_library_api::home::date::Date;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Call, Stop, library, ok, owner, trusted, untrusted};
use crate::Services;

async fn source_owner<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await
}

async fn answer<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    change: impl FnOnce(&rusqlite::Connection, &str, Date, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<Response, Stop> {
    let home = api
        .db(move |store| {
            store.write(|tx| {
                let connection =
                    S::AccountsReader::active_connection(tx)?.ok_or(Error::Failure("reader_unavailable"))?;
                let now = now();
                let today = S::LibraryHomeEditions::today(now);
                change(tx, &connection, today, now)?;
                S::LibraryHomeAdmin::view(tx, &connection, today, now)
            })
        })
        .await?;
    Ok(ok(&home))
}

pub(super) async fn view<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    library(api).await?;
    answer(api, |_, _, _, _| Ok(())).await
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    library(api).await?;
    let change: Change = call.json(2048, "invalid_home_change").await?;
    answer(api, move |tx, connection, today, now| {
        S::LibraryHomeAdmin::change(tx, connection, today, &change, now)
    })
    .await
}

pub(super) async fn add_date<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    source_owner(api, &call.parts).await?;
    library(api).await?;
    let input: DateInput = call.json(2048, "invalid_home_date").await?;
    let refused = || Stop::Fail(Error::Failure("invalid_home_date"));
    let starts = Date::parse(&input.starts).ok_or_else(refused)?;
    let ends = Date::parse(&input.ends).ok_or_else(refused)?;
    answer(api, move |tx, _, today, now| {
        S::LibraryHomeEditions::add_date(tx, today, (&input.title, starts, ends, &input.words), now)
    })
    .await
}

pub(super) async fn remove_date<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    source_owner(api, parts).await?;
    library(api).await?;
    let shaped = id.len() == 13
        && id.starts_with("date-")
        && id[5..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !shaped {
        return Err(Stop::Fail(Error::Failure("home_date_not_found")));
    }
    answer(api, move |tx, _, today, _| {
        S::LibraryHomeEditions::remove_date(tx, today, &id)
    })
    .await
}

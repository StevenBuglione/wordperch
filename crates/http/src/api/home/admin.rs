use std::sync::Arc;
use wordperch_library_api::home::admin::Admin as _;
use wordperch_library_api::home::editions::Editions as _;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_core::language::Language;
use wordperch_library_api::home::admin::{Change, DateInput};
use wordperch_library_api::home::calendar::DateDraft;
use wordperch_library_api::home::date::Date;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Call, Stop, library, ok, sent_from_here};
use super::super::support::language;
use crate::Services;

async fn answer<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    language: Language,
    change: impl FnOnce(&rusqlite::Connection, &str, Date, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<Response, Stop> {
    let home = api
        .db(move |store| {
            store.write(|tx| {
                let connection = super::first_library::<S>(tx)?;
                let now = now();
                let today = S::LibraryHomeEditions::today(now);
                change(tx, &connection, today, now)?;
                S::LibraryHomeAdmin::view(tx, &connection, today, now, language)
            })
        })
        .await?;
    Ok(ok(&home))
}

pub(super) async fn view<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    library(api).await?;
    answer(api, language(parts), |_, _, _, _| Ok(())).await
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    library(api).await?;
    let change: Change = call.json(2048, "invalid_home_change").await?;
    answer(api, language(&call.parts), move |tx, connection, today, now| {
        S::LibraryHomeAdmin::change(tx, connection, today, &change, now)
    })
    .await
}

pub(super) async fn add_date<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    library(api).await?;
    let (input, starts, ends) = dated(call).await?;
    answer(api, language(&call.parts), move |tx, _, today, now| {
        S::LibraryHomeEditions::add_date(tx, today, draft(&input, starts, ends), now)
    })
    .await
}

async fn dated(call: &mut Call) -> Result<(DateInput, Date, Date), Stop> {
    let input: DateInput = call.json(2048, "invalid_home_date").await?;
    let refused = || Stop::Fail(Error::Failure("invalid_home_date"));
    let starts = Date::parse(&input.starts).ok_or_else(refused)?;
    let ends = Date::parse(&input.ends).ok_or_else(refused)?;
    Ok((input, starts, ends))
}

fn draft(input: &DateInput, starts: Date, ends: Date) -> DateDraft<'_> {
    DateDraft {
        title: &input.title,
        starts,
        ends,
        words: input.words.as_deref(),
        yearly: input.yearly,
    }
}

fn shaped(id: &str) -> Result<(), Stop> {
    let digits = id.strip_prefix("date-").filter(|d| d.len() == 8);
    digits
        .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        .then_some(())
        .ok_or(Stop::Fail(Error::Failure("home_date_not_found")))
}

pub(super) async fn change_date<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    library(api).await?;
    shaped(&id)?;
    let (input, starts, ends) = dated(call).await?;
    answer(api, language(&call.parts), move |tx, _, today, _| {
        S::LibraryHomeEditions::change_date(tx, today, &id, draft(&input, starts, ends))
    })
    .await
}

pub(super) async fn remove_date<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    library(api).await?;
    shaped(&id)?;
    answer(api, language(parts), move |tx, _, today, _| {
        S::LibraryHomeEditions::remove_date(tx, today, &id)
    })
    .await
}

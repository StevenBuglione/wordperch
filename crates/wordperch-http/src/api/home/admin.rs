//! The owner's Home controls (Kotlin `library/HomeRoutes.kt`): `GET` and `PUT /api/v2/admin/home`, and the owner's
//! dates. Kotlin's while it has a local model (S5h): its view says the model is there, and turning it on runs it.

use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts::{Error, now, reader as readers};
use wordperch_library::home::admin::{self, Change, DateInput};
use wordperch_library::home::date::Date;
use wordperch_library::home::editions;

use super::super::Api;
use super::super::account::{Call, Stop, library, ok, owner, trusted, untrusted};

/// Kotlin's `sourceOwner`: a trusted origin, then the owner's session.
async fn source_owner(api: &Arc<Api>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await
}

/// The owner's controls are Kotlin's while it has a local model.
fn rust_answers(api: &Api) -> Result<(), Stop> {
    if api.config.local_model {
        Err(Stop::Forward)
    } else {
        Ok(())
    }
}

/// The owner's view after `change`, in one transaction: today's edition is built and saved when it is missing.
async fn answer<T: Send + 'static>(
    api: &Arc<Api>,
    change: impl FnOnce(&rusqlite::Connection, &str, Date, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<Response, Stop> {
    let home = api
        .db(move |store| {
            store.write(|tx| {
                let connection = readers::active_connection(tx)?.ok_or(Error::Failure("reader_unavailable"))?;
                let now = now();
                let today = editions::today(tx, now)?;
                change(tx, &connection, today, now)?;
                admin::view(tx, &connection, today, now)
            })
        })
        .await?;
    Ok(ok(&home))
}

/// `GET /api/v2/admin/home`.
pub(super) async fn view(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    rust_answers(api)?;
    owner(api, parts).await?;
    library(api).await?;
    answer(api, |_, _, _, _| Ok(())).await
}

/// `PUT /api/v2/admin/home`.
pub(super) async fn change(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    rust_answers(api)?;
    source_owner(api, &call.parts).await?;
    library(api).await?;
    let change: Change = call.json(2048).await?;
    answer(api, move |tx, connection, today, now| {
        admin::change(tx, connection, today, &change, now)
    })
    .await
}

/// `POST /api/v2/admin/home/dates`.
pub(super) async fn add_date(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    rust_answers(api)?;
    source_owner(api, &call.parts).await?;
    library(api).await?;
    let input: DateInput = call.json(2048).await?;
    let refused = || Stop::Fail(Error::Failure("invalid_home_date"));
    let starts = Date::parse(&input.starts).ok_or_else(refused)?;
    let ends = Date::parse(&input.ends).ok_or_else(refused)?;
    if starts.plus(62).is_none() {
        // Java throws past `LocalDate.MAX`: Kotlin's reply.
        return Err(Stop::Forward);
    }
    answer(api, move |tx, _, today, now| {
        editions::add_date(tx, today, (&input.title, starts, ends, &input.words), now)
    })
    .await
}

/// `DELETE /api/v2/admin/home/dates/{id}`.
pub(super) async fn remove_date(api: &Arc<Api>, parts: &Parts, id: String) -> Result<Response, Stop> {
    rust_answers(api)?;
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
    answer(api, move |tx, _, today, _| editions::remove_date(tx, today, &id)).await
}

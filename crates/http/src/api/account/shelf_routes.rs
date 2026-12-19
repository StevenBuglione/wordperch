use super::super::Api;
use crate::Services;
use axum::http::request::Parts;
use axum::response::Response;
use std::sync::Arc;
use wordperch_library_api::shelves;
use wordperch_library_api::shelves::Shelves as _;

use super::{Call, Stop, act, early, id_in, no_content, ok, token, trusted, untrusted};

pub(super) fn shelf_id(id: &str) -> Result<(), Stop> {
    early(id_in(id, 8..=64, "shelf_not_found"))
}

pub(super) async fn create_shelf<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: shelves::Input = call.json(20_000, "invalid_shelf").await?;
    let token = token(api, &call.parts, false).await?;
    let shelf = act(api, token, false, true, move |db, g, now| {
        S::LibraryShelves::create(db, &g.id, &input, now)
    })
    .await?;
    Ok(ok(&shelf))
}

pub(super) async fn order_shelves<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let order: shelves::Order = call.json(20_000, "invalid_shelf_order").await?;
    let token = token(api, &call.parts, false).await?;
    act(api, token, false, true, move |db, g, _| {
        S::LibraryShelves::order(db, &g.id, &order)
    })
    .await?;
    Ok(no_content())
}

pub(super) async fn update_shelf<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let input: shelves::Input = call.json(20_000, "invalid_shelf").await?;
    let token = token(api, &call.parts, false).await?;
    let shelf = act(api, token, false, true, move |db, g, now| {
        S::LibraryShelves::update(db, &g.id, &id, &input, now)
    })
    .await?;
    Ok(ok(&shelf))
}

pub(super) async fn remove_shelf<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let token = token(api, parts, false).await?;
    act(api, token, false, true, move |db, g, _| {
        S::LibraryShelves::remove(db, &g.id, &id)
    })
    .await?;
    Ok(no_content())
}

pub(super) async fn change_shelf_books<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let change: shelves::BooksChange = call.json(200_000, "invalid_shelf").await?;
    let token = token(api, &call.parts, false).await?;
    let shelf = act(api, token, false, true, move |db, g, now| {
        S::LibraryShelves::change_books(db, &g.id, &id, &change, now)
    })
    .await?;
    Ok(ok(&shelf))
}

pub(super) async fn order_shelf_books<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let order: shelves::Order = call.json(1_100_000, "invalid_shelf_order").await?;
    let token = token(api, &call.parts, false).await?;
    act(api, token, false, true, move |db, g, now| {
        S::LibraryShelves::order_books(db, &g.id, &id, &order, now)
    })
    .await?;
    Ok(no_content())
}

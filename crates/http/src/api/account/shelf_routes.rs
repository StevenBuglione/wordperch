use super::super::Api;
use crate::Services;
use axum::http::request::Parts;
use axum::response::Response;
use std::sync::Arc;
use wordperch_library_api::shelves;
use wordperch_library_api::shelves::Shelves as _;

use wordperch_accounts_api::reader::Reader as _;
use wordperch_store::Error;

use super::{Call, Private, Stop, act, early, id_in, no_content, ok, token, trusted, untrusted};

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    Get { display: bool, id: String },
    Create,
    Order,
    Update(String),
    Remove(String),
    ChangeBooks { display: bool, id: String },
    OrderBooks(String),
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    route: Route,
) -> (Private, Result<Response, Stop>) {
    match route {
        Route::Get { display, id } => (Private::Before, shelf(api, &call.parts, display, id).await),
        Route::Create => (Private::Before, create_shelf(api, call).await),
        Route::Order => (Private::After, order_shelves(api, call).await),
        Route::Update(id) => (Private::Before, update_shelf(api, call, id).await),
        Route::Remove(id) => (Private::After, remove_shelf(api, &call.parts, id).await),
        Route::ChangeBooks { display, id } => (Private::Before, change_shelf_books(api, call, display, id).await),
        Route::OrderBooks(id) => (Private::After, order_shelf_books(api, call, id).await),
    }
}

pub(super) fn shelf_id(id: &str) -> Result<(), Stop> {
    early(id_in(id, 8..=64, "shelf_not_found"))
}

async fn create_shelf<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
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

async fn order_shelves<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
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

async fn update_shelf<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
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

async fn remove_shelf<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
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

async fn change_shelf_books<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    shelf_id(&id)?;
    let change: shelves::BooksChange = call.json(200_000, "invalid_shelf").await?;
    let token = token(api, &call.parts, display).await?;
    let shelf = act(api, token, display, true, move |db, g, now| {
        S::LibraryShelves::change_books(db, &g.id, &id, &change, now)
    })
    .await?;
    Ok(ok(&shelf))
}

async fn order_shelf_books<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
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

async fn shelf<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool, id: String) -> Result<Response, Stop> {
    shelf_id(&id)?;
    let token = token(api, parts, display).await?;
    let shelf = act(api, token, display, false, move |db, g, now| {
        let connection = S::AccountsReader::source_for(db, g, now)?.ok_or(Error::Failure("sign_in_required"))?;
        S::LibraryShelves::get(db, &g.id, &connection, &id)
    })
    .await?;
    Ok(ok(&shelf))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::api::signed_in::tests::{From, House};

    #[tokio::test]
    async fn a_collection_opens_on_a_server_with_only_its_own_books() {
        let house = House::new();
        house.library();
        let phone = house.enroll("ada", From::App("phone", "iPhone")).await;
        let made = house
            .call(
                "POST",
                "me/shelves",
                &phone,
                json!({ "name": "By the sea", "kind": "collection" }),
            )
            .await;
        let path = format!("me/shelves/{}", made.body["id"].as_str().unwrap());
        let opened = house.call("GET", &path, &phone, Value::Null).await;
        assert_eq!((opened.status, &opened.body["name"]), (200, &json!("By the sea")));
    }
}

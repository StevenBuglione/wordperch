use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::members::Members as _;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_core::utf16;
use wordperch_store::Error;

use super::super::Api;
use super::{Call, Private, Stop, ok, token, trusted, untrusted};
use crate::Services;

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    List,
    Link,
    Unlink(String),
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    route: Route,
) -> (Private, Result<Response, Stop>) {
    match route {
        Route::List => (Private::After, library_accounts(api, &call.parts).await),
        Route::Link => (Private::After, link_library(api, call).await),
        Route::Unlink(key) => (Private::After, unlink_library(api, &call.parts, key).await),
    }
}

async fn library_accounts<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    api.db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, wordperch_store::now()))
        .await?;
    Ok(ok(&serde_json::json!({ "libraries": [] })))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    secret: String,
    #[serde(default, rename = "label")]
    _label: Option<String>,
}

async fn link_library<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: Credential = call.json(8_192 + 512, "invalid_credential").await?;
    if utf16::utf16_len(utf16::trim(&input.secret)) < 8 {
        return Err(Stop::Fail(Error::Failure("invalid_credential")));
    }
    let token = token(api, &call.parts, false).await?;
    api.db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, wordperch_store::now()))
        .await?;
    Err(Stop::Fail(Error::Failure("library_not_found")))
}

async fn unlink_library<S: Services>(api: &Arc<Api<S>>, parts: &Parts, key: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    api.db(move |store| {
        let now = wordperch_store::now();
        let grant = S::AccountsReader::signed_in(store, token.as_deref(), false, now)?;
        store.write(|tx| S::LibraryMembers::unlink_account(tx, &grant.id, &key, now))
    })
    .await?;
    Ok(ok(&serde_json::json!({ "libraries": [] })))
}

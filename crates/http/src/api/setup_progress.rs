use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_accounts_api::owner::Owner as _;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::Serialize;
use wordperch_accounts_api::household;

use super::Api;
use super::installation_key::{self, KeyState};
use super::support::{body, cookie, error, failure, failure_after_private, private_json, text};
use crate::Services;

async fn owner_session<S: Services>(api: &Arc<Api<S>>, token: Option<String>) -> Result<(), Response> {
    let found = api
        .db(move |store| store.read(|db| S::AccountsOwner::for_session(db, token.as_deref(), wordperch_store::now())))
        .await;
    match found {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(error(StatusCode::FORBIDDEN, "owner_required")),
        Err(e) => Err(failure(&e)),
    }
}

#[derive(Serialize)]
struct SetupProgress {
    #[serde(flatten)]
    household: household::Progress,
    key: KeyState,
}

pub(super) async fn show<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let token = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    if let Err(refused) = owner_session(api, token).await {
        return refused;
    }
    let key = api.config.key_file.clone();
    let progress = api
        .db(move |store| {
            store.write(|tx| {
                Ok::<_, wordperch_store::Error>(SetupProgress {
                    household: S::AccountsHousehold::progress(tx)?,
                    key: installation_key::state(key.as_deref(), tx)?,
                })
            })
        })
        .await;
    progress.map_or_else(|e| failure_after_private(&e), |p| private_json(StatusCode::OK, &p))
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if !api.trusted(request.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok())) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    let token = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    if let Err(refused) = owner_session(api, token).await {
        return refused;
    }
    let bytes = match body(request, 2048).await {
        Ok(bytes) => bytes,
        Err(refused) => return refused,
    };
    let text = match text(&bytes) {
        Ok(text) => text,
        Err(refused) => return refused,
    };
    let Ok(asked) = serde_json::from_str::<household::Change>(text) else {
        return error(StatusCode::BAD_REQUEST, "invalid_setup_change");
    };
    let key = api.config.key_file.clone();
    let progress = api
        .db(move |store| {
            store.write(|tx| {
                Ok::<_, wordperch_store::Error>(SetupProgress {
                    household: S::AccountsHousehold::change(tx, &asked)?,
                    key: installation_key::state(key.as_deref(), tx)?,
                })
            })
        })
        .await;
    progress.map_or_else(|e| failure_after_private(&e), |p| private_json(StatusCode::OK, &p))
}

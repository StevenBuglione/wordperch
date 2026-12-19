use std::sync::Arc;
use wordperch_accounts_api::keys::Keys as _;
use wordperch_accounts_api::reader::Reader as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use wordperch_accounts_api::keys::Access;

use super::Api;
use super::support::{error, failure};
use crate::Services;

#[derive(Clone, Debug)]
pub(super) struct KeyUse {
    access: Arc<Access>,
    token: String,
    method: String,
    path: String,
}

fn bearer<S: Services>(headers: &HeaderMap) -> Option<&str> {
    S::AccountsKeys::bearer(headers.get(header::AUTHORIZATION)?.to_str().ok()?)
}

pub(super) fn keyed<S: Services>(headers: &HeaderMap) -> bool {
    bearer::<S>(headers).is_some()
}

pub(super) async fn check<S: Services>(
    api: &Arc<Api<S>>,
    mut request: Request,
) -> Result<(Request, Option<KeyUse>), Response> {
    let Some(token) = bearer::<S>(request.headers()).map(str::to_owned) else {
        return Ok((request, None));
    };
    let method = request.method().as_str().to_owned();
    let path = super::Respelled::path(&request).to_owned();
    let below = match path.strip_prefix(api.base.as_str()) {
        Some(rest) if !api.base.is_empty() && rest.starts_with('/') => rest,
        _ => path.as_str(),
    };
    let scope = S::AccountsKeys::scope_for(&method, below);
    let t = token.clone();
    let checked = api
        .db(move |store| {
            store.write(|tx| {
                let connection = S::AccountsReader::active_connection(tx)?;
                S::AccountsKeys::authenticate(tx, &t, connection.as_deref(), wordperch_store::now(), true)
            })
        })
        .await;
    let access = match checked {
        Ok(Some(access)) => Arc::new(access),
        Ok(None) => return Err(error(StatusCode::UNAUTHORIZED, "api_key_invalid")),
        Err(e) => return Err(failure(&e)),
    };
    let key = KeyUse {
        access,
        token,
        method,
        path,
    };
    if !key.access.may(scope) {
        let refusal = error(StatusCode::FORBIDDEN, "api_key_scope");
        key.logged(api, refusal.status()).await;
        return Err(refusal);
    }
    request.extensions_mut().insert(key.clone());
    Ok((request, Some(key)))
}

pub(super) fn logged<S: Services>(api: &Arc<Api<S>>, key: Option<KeyUse>, reply: Response) -> Response {
    if let Some(key) = key {
        let (api, status) = (Arc::clone(api), reply.status());
        tokio::spawn(async move { key.logged(&api, status).await });
    }
    reply
}

impl KeyUse {
    pub(super) fn reader_token(&self) -> Option<String> {
        self.access.principal.is_some().then(|| self.token.clone())
    }

    pub(super) fn principal(&self) -> Option<String> {
        self.access.principal.clone()
    }

    async fn logged<S: Services>(&self, api: &Arc<Api<S>>, status: StatusCode) {
        let (access, method, path) = (Arc::clone(&self.access), self.method.clone(), self.path.clone());
        let written = api
            .db(move |store| {
                store.write(|tx| {
                    S::AccountsKeys::log_use(tx, &access, &method, &path, status.as_u16(), wordperch_store::now())
                })
            })
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "a script key's use was not logged");
        }
    }
}

pub(super) fn of(parts: &Parts) -> Option<&KeyUse> {
    parts.extensions.get::<KeyUse>()
}

pub(super) fn owner_key(parts: &Parts) -> bool {
    parts.extensions.get::<KeyUse>().is_some_and(|key| key.access.owner())
}

pub(super) fn carried(parts: &Parts) -> bool {
    parts.extensions.get::<KeyUse>().is_some()
}

//! Scripts' API keys on every request Rust answers (Kotlin `enforceApiKeys`, `keys/ApiKeyRoutes.kt`; M10 slice 3a).
//!
//! Kotlin checks a key before any route runs: a first `Authorization` that is a script key in form
//! (`ApiKeys.bearer`) is authenticated, its last use touched at most once a minute; a key that isn't live gets 401
//! `api_key_invalid`, and one without the scope the route needs, or calling a route no key may call (`ApiRoutes`),
//! gets 403 `api_key_scope`. Every request a live key makes goes to its use log with the status it got, a refusal
//! included, written beside the reply. A request the key may make goes on carrying it ([`KeyUse`]): a reader's key
//! acts as its reader (`readerToken()`), the owner's as the owner in Admin (`ownerKey()`), and either passes the
//! `Origin` check a browser's change needs (`trustedMutation`). Any other `Authorization` is left alone.
//!
//! A request a route then gives back to Kotlin isn't logged here: Kotlin checks the key again (its last use is fresh,
//! so nothing more is touched) and logs it itself.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use wordperch_accounts::keys::{self, Access};

use super::Api;
use super::support::{error, failure};

/// A request a live key may make: the key, and what its use log records of the request.
#[derive(Clone, Debug)]
pub(super) struct KeyUse {
    access: Arc<Access>,
    token: String,
    method: String,
    path: String,
}

/// The script key in the request's first `Authorization` (`ApiKeys.bearer`), if it is one in form.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    keys::bearer(headers.get(header::AUTHORIZATION)?.to_str().ok()?)
}

/// Whether the request carries a script key in form, which Kotlin checks before any route.
pub(super) fn keyed(headers: &HeaderMap) -> bool {
    bearer(headers).is_some()
}

/// `enforceApiKeys`: the request again, carrying its key when it has one the route allows, or the refusal, already
/// logged. The route's scope is read below the base path.
pub(super) async fn check(api: &Arc<Api>, mut request: Request) -> Result<(Request, Option<KeyUse>), Response> {
    let Some(token) = bearer(request.headers()).map(str::to_owned) else {
        return Ok((request, None));
    };
    let method = request.method().as_str().to_owned();
    // Kotlin reads the path as sent, before routing reads it its own way.
    let path = super::Respelled::path(&request).to_owned();
    let below = match path.strip_prefix(api.base.as_str()) {
        Some(rest) if !api.base.is_empty() && rest.starts_with('/') => rest,
        _ => path.as_str(),
    };
    let scope = keys::scope_for(&method, below);
    let t = token.clone();
    let checked = api
        .db(move |store| {
            store.write(|tx| {
                let connection = wordperch_accounts::reader::active_connection(tx)?;
                keys::authenticate(tx, &t, connection.as_deref(), wordperch_accounts::now(), true)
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

/// `ApiKeyUse`: `reply` as is, its status kept in the use log of the request's key, if any, written beside it. A
/// failure to write it never changes the reply, as Kotlin's `runCatching`.
pub(super) fn logged(api: &Arc<Api>, key: Option<KeyUse>, reply: Response) -> Response {
    if let Some(key) = key {
        let (api, status) = (api.clone(), reply.status());
        tokio::spawn(async move { key.logged(&api, status).await });
    }
    reply
}

impl KeyUse {
    /// Kotlin's `readerToken()` while the request carries a key: the key itself for a reader's key, which acts as
    /// its reader, nobody for the owner's.
    pub(super) fn reader_token(&self) -> Option<String> {
        self.access.principal.is_some().then(|| self.token.clone())
    }

    /// The reader the key acts for (`key.principal`), `None` for the owner's key.
    pub(super) fn principal(&self) -> Option<String> {
        self.access.principal.clone()
    }

    async fn logged(&self, api: &Arc<Api>, status: StatusCode) {
        let (access, method, path) = (self.access.clone(), self.method.clone(), self.path.clone());
        let written = api
            .db(move |store| {
                store.write(|tx| keys::log_use(tx, &access, &method, &path, status.as_u16(), wordperch_accounts::now()))
            })
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "a script key's use was not logged");
        }
    }
}

/// The key a request the route allows carries, if any.
pub(super) fn of(parts: &Parts) -> Option<&KeyUse> {
    parts.extensions.get::<KeyUse>()
}

/// Kotlin's `ownerKey() != null`: the owner's key with the admin scope, which acts as the owner.
pub(super) fn owner_key(parts: &Parts) -> bool {
    parts.extensions.get::<KeyUse>().is_some_and(|key| key.access.owner())
}

/// Whether the request carries a script's key, which a browser never adds by itself, so it needs no `Origin`.
pub(super) fn carried(parts: &Parts) -> bool {
    parts.extensions.get::<KeyUse>().is_some()
}

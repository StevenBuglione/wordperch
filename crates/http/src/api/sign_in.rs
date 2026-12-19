use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use wordperch_accounts_api::identity::Identity as _;
use wordperch_accounts_api::oidc_sign_in::OidcSignIn as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_accounts_api::reader::Reader as _;

use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use wordperch_accounts_api::identity;
use wordperch_accounts_api::identity::OidcSettings;
use wordperch_accounts_api::oidc::OidcClient as _;
use wordperch_crypto::{Aead, aad};
use wordperch_store::Error;

use super::Api;
use super::support::{body, cookie, error, failure, failure_after_private, private, private_json, text};
use crate::Services;

pub(super) const OWNER_COOKIE: &str = "wordperch-owner";
pub(super) const READER_COOKIE: &str = "wordperch-reader";

#[derive(Debug)]
pub(crate) struct Identity<C> {
    pub(super) key: OnceLock<Arc<Aead>>,
    client: Mutex<Option<(OidcSettings, u64, Arc<C>)>>,
    generation: AtomicU64,
}

impl<C> Default for Identity<C> {
    fn default() -> Self {
        Self {
            key: OnceLock::new(),
            client: Mutex::new(None),
            generation: AtomicU64::new(0),
        }
    }
}

impl<S: Services> Api<S> {
    pub(super) async fn installation_key(&self) -> Option<Arc<Aead>> {
        if !self.serves_library().await {
            return None;
        }
        if let Some(key) = self.identity.key.get() {
            return Some(Arc::clone(key));
        }
        let path = self.config.key_file.as_ref()?;
        match wordperch_crypto::tink::read_key(path) {
            Ok(key) => Some(Arc::clone(self.identity.key.get_or_init(|| Arc::new(key)))),
            Err(e) => {
                tracing::warn!(error = %e, "the installation key could not be read");
                None
            }
        }
    }

    pub(super) async fn provider(
        self: &Arc<Self>,
        key: Option<Arc<Aead>>,
    ) -> wordperch_store::Result<Option<Arc<S::AccountsOidc>>> {
        let api = Arc::clone(self);
        let settings = self
            .db(move |store| store.read(|db| S::AccountsIdentity::provider(db, &api.config.identity, key.as_deref())))
            .await?;
        Ok(settings.map(|s| self.client_for(s)))
    }

    fn client_for(&self, settings: OidcSettings) -> Arc<S::AccountsOidc> {
        let generation = self.identity.generation.load(Ordering::Acquire);
        let mut slot = self
            .identity
            .client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((kept, made, client)) = slot.as_ref()
            && *kept == settings
            && *made == generation
        {
            return Arc::clone(client);
        }
        let client = Arc::new(S::AccountsOidc::new(settings.clone()));
        *slot = Some((settings, generation, Arc::clone(&client)));
        client
    }

    fn identity_changed(&self) {
        self.identity.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub(super) async fn principal_of(
        self: &Arc<Self>,
        token: Option<String>,
    ) -> wordperch_store::Result<Option<String>> {
        self.db(move |store| {
            let now = wordperch_store::now();
            let grant = store.read(|db| -> wordperch_store::Result<_> {
                let connection = S::AccountsReader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                S::AccountsReader::grant(db, token.as_deref(), &connection, now)
            });
            let grant = match grant {
                Ok(grant) => grant,
                Err(Error::Failure(_)) => return Ok(None),
                Err(e) => return Err(e),
            };
            if grant.renew {
                store.write(|tx| S::AccountsReader::renew(tx, &grant.digest, now))?;
            }
            Ok(Some(grant.id))
        })
        .await
    }

    async fn owner_signed_in(self: &Arc<Self>, token: Option<String>) -> wordperch_store::Result<bool> {
        self.db(move |store| {
            store.read(|db| S::AccountsOwner::for_session(db, token.as_deref(), wordperch_store::now()))
        })
        .await
        .map(|owner| owner.is_some())
    }
}

fn origin(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

async fn owner<S: Services>(api: &Arc<Api<S>>, headers: &HeaderMap) -> Result<(), Response> {
    match api
        .owner_signed_in(cookie(headers, OWNER_COOKIE).map(str::to_owned))
        .await
    {
        Ok(true) => Ok(()),
        Ok(false) => Err(error(StatusCode::FORBIDDEN, "owner_required")),
        Err(e) => Err(failure(&e)),
    }
}

async fn source_owner<S: Services>(api: &Arc<Api<S>>, headers: &HeaderMap) -> Result<(), Response> {
    if !api.trusted(origin(headers)) {
        return Err(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    owner(api, headers).await
}

async fn setup<S: Services>(api: &Arc<Api<S>>, key: Option<Arc<Aead>>) -> Response {
    let reader = Arc::clone(api);
    let page = api
        .db(move |store| store.read(|db| S::AccountsIdentity::setup(db, &reader.config.identity, key.as_deref())))
        .await;
    page.map_or_else(|e| failure(&e), |page| private_json(StatusCode::OK, &page))
}

async fn signed_in_reader<S: Services>(api: &Arc<Api<S>>, headers: &HeaderMap) -> Result<String, Response> {
    if !api.serves_library().await {
        return Err(failure(&Error::Failure("reader_unavailable")));
    }
    let token = cookie(headers, READER_COOKIE).map(str::to_owned);
    match api.principal_of(token).await {
        Ok(Some(principal)) => Ok(principal),
        Ok(None) => Err(failure(&Error::Failure("sign_in_required"))),
        Err(e) => Err(failure(&e)),
    }
}

pub(super) async fn methods<S: Services>(api: &Arc<Api<S>>) -> Response {
    let key = api.installation_key().await;
    let reader = Arc::clone(api);
    let answer = api
        .db(move |store| {
            store.read(|db| {
                let env = &reader.config.identity;
                let kavita = S::AccountsIdentity::password_sign_in(db, env, key.as_deref())?;
                let provider = S::AccountsIdentity::provider(db, env, key.as_deref())?;
                Ok(json!({ "kavita": kavita, "oidc": provider.map(|p| json!({ "name": p.name })) }))
            })
        })
        .await;
    answer.map_or_else(
        |e| failure_after_private(&e),
        |body| private_json(StatusCode::OK, &body),
    )
}

pub(super) async fn mine<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    let principal = match signed_in_reader(api, request.headers()).await {
        Err(refused) => return refused,
        Ok(principal) => principal,
    };
    let key = api.installation_key().await;
    let reader = Arc::clone(api);
    let answer = api
        .db(move |store| {
            store.read(|db| {
                let env = &reader.config.identity;
                let provider = S::AccountsIdentity::provider(db, env, key.as_deref())?;
                let linked = match &provider {
                    Some(p) => S::AccountsOidcSignIn::link_of(db, &principal, &p.issuer)?,
                    None => None,
                };
                Ok(json!({
                    "kavita": S::AccountsIdentity::password_sign_in(db, env, key.as_deref())?,
                    "oidc": provider.map(|p| json!({ "name": p.name })),
                    "linked": linked.map(|(at, signed)| json!({ "linkedAt": at, "signedInAt": signed })),
                }))
            })
        })
        .await;
    answer.map_or_else(|e| failure(&e), |body| private_json(StatusCode::OK, &body))
}

pub(super) async fn unlink<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if !api.trusted(origin(request.headers())) {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    }
    let principal = match signed_in_reader(api, request.headers()).await {
        Err(refused) => return refused,
        Ok(principal) => principal,
    };
    let done = api
        .db(move |store| store.write(|tx| S::AccountsOidcSignIn::unlink(tx, &principal)))
        .await;
    match done {
        Ok(()) => {
            let mut reply = StatusCode::NO_CONTENT.into_response();
            private(reply.headers_mut());
            reply
        }
        Err(e) => failure(&e),
    }
}

pub(super) async fn admin<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Err(refused) = owner(api, request.headers()).await {
        return refused;
    }
    let key = api.installation_key().await;
    setup(api, key).await
}

async fn input<T: serde::de::DeserializeOwned>(request: Request, maximum: usize, code: &str) -> Result<T, Response> {
    let bytes = body(request, maximum).await?;
    serde_json::from_str(text(&bytes)?).map_err(|_| error(StatusCode::BAD_REQUEST, code))
}

pub(super) async fn save<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return refused;
    }
    let key = api.installation_key().await;
    let change: identity::Change = match input(request, 16_384, "oidc_misconfigured").await {
        Ok(change) => change,
        Err(refused) => return refused,
    };
    let reader = Arc::clone(api);
    let opened = key.clone();
    let checked = api
        .db(move |store| {
            store.read(|db| S::AccountsIdentity::check(db, &reader.config.identity, opened.as_deref(), change))
        })
        .await;
    let checked = match checked {
        Ok(Ok(checked)) => checked,
        Ok(Err(reason)) => {
            let status = if reason == "oidc_managed_by_environment" {
                StatusCode::CONFLICT
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            };
            return error(status, reason);
        }
        Err(e) => return failure(&e),
    };
    if let Err(refused) = S::AccountsOidc::new(checked.settings.clone()).check().await {
        return error(StatusCode::UNPROCESSABLE_ENTITY, refused.0);
    }
    let sealed = match (&checked.secret, &checked.settings.client_secret) {
        (identity::SecretChange::Set, Some(secret)) => {
            let Some(key) = &key else {
                return error(StatusCode::UNPROCESSABLE_ENTITY, "oidc_secret_unavailable");
            };
            match key.encrypt(secret.as_bytes(), aad::OIDC_CLIENT_SECRET) {
                Ok(sealed) => Some(sealed),
                Err(e) => return super::support::internal(&e.to_string()),
            }
        }
        _ => None,
    };
    let saved = api
        .db(move |store| {
            store.write(|tx| S::AccountsIdentity::save(tx, &checked, sealed.as_deref(), wordperch_store::now()))
        })
        .await;
    if let Err(e) = saved {
        return failure(&e);
    }
    api.identity_changed();
    setup(api, key).await
}

pub(super) async fn remove<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return refused;
    }
    let key = api.installation_key().await;
    let reader = Arc::clone(api);
    let removed = api
        .db(move |store| store.write(|tx| S::AccountsIdentity::remove(tx, &reader.config.identity)))
        .await;
    match removed {
        Ok(Ok(())) => {}
        Ok(Err(reason)) => return error(StatusCode::CONFLICT, reason),
        Err(e) => return failure(&e),
    }
    api.identity_changed();
    setup(api, key).await
}

pub(super) async fn password<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return refused;
    }
    let key = api.installation_key().await;
    let change: identity::PasswordChange = match input(request, 256, "invalid_request").await {
        Ok(change) => change,
        Err(refused) => return refused,
    };
    let reader = Arc::clone(api);
    let opened = key.clone();
    let set = api
        .db(move |store| {
            store.write(|tx| {
                S::AccountsIdentity::set_password_sign_in(tx, &reader.config.identity, opened.as_deref(), change.on)
            })
        })
        .await;
    match set {
        Ok(Ok(())) => {}
        Ok(Err(reason)) => return error(StatusCode::CONFLICT, reason),
        Err(e) => return failure(&e),
    }
    api.identity_changed();
    setup(api, key).await
}

pub(super) async fn groups<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return refused;
    }
    let key = api.installation_key().await;
    let groups: Vec<identity::GroupPermissionInput> = match input(request, 65_536, "invalid_permissions").await {
        Ok(groups) => groups,
        Err(refused) => return refused,
    };
    let groups: Vec<identity::GroupPermission> = groups.into_iter().map(Into::into).collect();
    if !S::AccountsIdentity::groups_valid(&groups) {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_permissions");
    }
    let replaced = api
        .db(move |store| store.write(|tx| S::AccountsIdentity::replace_groups(tx, &groups, wordperch_store::now())))
        .await;
    if let Err(e) = replaced {
        return failure(&e);
    }
    api.identity_changed();
    setup(api, key).await
}

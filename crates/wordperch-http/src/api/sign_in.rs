//! How readers sign in, and the owner's sign-in settings (Kotlin `auth/SignInRoutes.kt`): `GET /api/v2/auth/methods`,
//! `GET /api/v2/me/sign-in`, `DELETE /api/v2/me/sign-in/oidc` and `/api/v2/admin/sign-in` with its password and
//! groups.
//!
//! Every change to the settings is followed by the `identity` invalidation, so Kotlin's cached provider (which its
//! Kavita sign-in and the requests Rust hands it still read) never acts on the old settings.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use wordperch_accounts::identity::{self, OidcSettings};
use wordperch_accounts::oidc::Client;
use wordperch_accounts::{Error, oidc_sign_in, owner, reader};
use wordperch_crypto::{Aead, aad};

use super::Api;
use super::support::{body, cookie, error, failure, failure_after_private, private, private_json, text};

pub(super) const OWNER_COOKIE: &str = "wordperch-owner";
pub(super) const READER_COOKIE: &str = "wordperch-reader";

/// What the sign-in routes keep between requests: the installation key once read, and the provider's relying party
/// with its discovery and key caches, rebuilt when the settings change.
#[derive(Debug, Default)]
pub(crate) struct Identity {
    pub(super) key: OnceLock<Arc<Aead>>,
    client: Mutex<Option<(OidcSettings, u64, Arc<Client>)>>,
    /// Bumped by every save or removal, so the next use builds a new client as Kotlin's `reload()` does.
    generation: AtomicU64,
}

/// Kotlin could not be asked whether it serves a library: the request goes to Kotlin instead.
pub(super) struct Unknown;

impl Api {
    /// The installation key when Kotlin serves a library (Kotlin's `setup.active`, which seals and opens secrets),
    /// `Ok(None)` when it serves none or the key file can't be read, `Err` when Kotlin couldn't be asked.
    pub(super) async fn installation_key(&self) -> Result<Option<Arc<Aead>>, Unknown> {
        if !self.library_served().await.ok_or(Unknown)? {
            return Ok(None);
        }
        if let Some(key) = self.identity.key.get() {
            return Ok(Some(key.clone()));
        }
        let Some(path) = &self.config.key_file else {
            return Ok(None);
        };
        match wordperch_crypto::tink::read_key(path) {
            Ok(key) => Ok(Some(self.identity.key.get_or_init(|| Arc::new(key)).clone())),
            Err(e) => {
                tracing::warn!(error = %e, "the installation key could not be read");
                Ok(None)
            }
        }
    }

    /// The provider readers sign in with now, read from the database (or the environment) on every call.
    pub(super) async fn provider(
        self: &Arc<Self>,
        key: Option<Arc<Aead>>,
    ) -> wordperch_accounts::Result<Option<Arc<Client>>> {
        let api = self.clone();
        let settings = self
            .db(move |store| store.read(|db| identity::provider(db, &api.config.identity, key.as_deref())))
            .await?;
        Ok(settings.map(|s| self.client_for(s)))
    }

    fn client_for(&self, settings: OidcSettings) -> Arc<Client> {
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
            return client.clone();
        }
        let client = Arc::new(Client::new(settings.clone()));
        *slot = Some((settings, generation, client.clone()));
        client
    }

    /// After a change to the owner's settings: a new relying party here, and Kotlin drops the provider it built.
    async fn identity_changed(&self) {
        self.identity.generation.fetch_add(1, Ordering::AcqRel);
        self.upstream.invalidate(&json!({ "scopes": ["identity"] })).await;
    }

    /// Kotlin's `principalOf` on the reader cookie: the reader it signs in (renewing the session as a read does,
    /// or a reader's script key as its reader), `Ok(None)` for nobody.
    pub(super) async fn principal_of(
        self: &Arc<Self>,
        token: Option<String>,
    ) -> wordperch_accounts::Result<Option<String>> {
        self.db(move |store| {
            let now = wordperch_accounts::now();
            let grant = store.read(|db| -> wordperch_accounts::Result<_> {
                let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                reader::grant(db, token.as_deref(), &connection, now)
            });
            let grant = match grant {
                Ok(grant) => grant,
                Err(Error::Failure(_)) => return Ok(None),
                Err(e) => return Err(e),
            };
            if grant.renew {
                store.write(|tx| reader::renew(tx, &grant.digest, now))?;
            }
            Ok(Some(grant.id))
        })
        .await
    }

    /// A live owner session's owner, from the owner cookie.
    async fn owner_signed_in(self: &Arc<Self>, token: Option<String>) -> wordperch_accounts::Result<bool> {
        self.db(move |store| store.read(|db| owner::for_session(db, token.as_deref(), wordperch_accounts::now())))
            .await
            .map(|owner| owner.is_some())
    }
}

fn origin(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

/// Kotlin's `call.owner(ctx)` for a browser.
async fn owner(api: &Arc<Api>, headers: &HeaderMap) -> Result<(), Response> {
    match api
        .owner_signed_in(cookie(headers, OWNER_COOKIE).map(str::to_owned))
        .await
    {
        Ok(true) => Ok(()),
        Ok(false) => Err(error(StatusCode::FORBIDDEN, "owner_required")),
        Err(e) => Err(failure(&e)),
    }
}

/// Kotlin's `sourceOwner` for a browser: a trusted origin, then a live owner session.
async fn source_owner(api: &Arc<Api>, headers: &HeaderMap) -> Result<(), Response> {
    if !api.trusted(origin(headers)) {
        return Err(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    owner(api, headers).await
}

/// The owner's setup page, as every admin sign-in route answers.
async fn setup(api: &Arc<Api>, key: Option<Arc<Aead>>) -> Response {
    let reader = api.clone();
    let page = api
        .db(move |store| store.read(|db| identity::setup(db, &reader.config.identity, key.as_deref())))
        .await;
    page.map_or_else(|e| failure(&e), |page| private_json(StatusCode::OK, &page))
}

/// The reader the cookie signs in for the `/me/sign-in` routes, or the reply Kotlin would give.
async fn signed_in_reader(api: &Arc<Api>, headers: &HeaderMap) -> Result<Result<String, Response>, Unknown> {
    let served = api.library_served().await.ok_or(Unknown)?;
    if !served {
        return Ok(Err(failure(&Error::Failure("reader_unavailable"))));
    }
    let token = cookie(headers, READER_COOKIE).map(str::to_owned);
    Ok(match api.principal_of(token).await {
        Ok(Some(principal)) => Ok(principal),
        Ok(None) => Err(failure(&Error::Failure("sign_in_required"))),
        Err(e) => Err(failure(&e)),
    })
}

/// `GET /api/v2/auth/methods`: the ways the sign-in screen offers, private before they are read.
pub(super) async fn methods(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let reader = api.clone();
    let answer = api
        .db(move |store| {
            store.read(|db| {
                let env = &reader.config.identity;
                let kavita = identity::password_sign_in(db, env, key.as_deref())?;
                let provider = identity::provider(db, env, key.as_deref())?;
                Ok(json!({ "kavita": kavita, "oidc": provider.map(|p| json!({ "name": p.name })) }))
            })
        })
        .await;
    Ok(answer.map_or_else(
        |e| failure_after_private(&e),
        |body| private_json(StatusCode::OK, &body),
    ))
}

/// `GET /api/v2/me/sign-in`: how the signed-in reader can sign in.
pub(super) async fn mine(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    let principal = match signed_in_reader(api, request.headers()).await {
        Err(Unknown) => return Err(request),
        Ok(Err(refused)) => return Ok(refused),
        Ok(Ok(principal)) => principal,
    };
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let reader = api.clone();
    let answer = api
        .db(move |store| {
            store.read(|db| {
                let env = &reader.config.identity;
                let provider = identity::provider(db, env, key.as_deref())?;
                let linked = match &provider {
                    Some(p) => oidc_sign_in::link_of(db, &principal, &p.issuer)?,
                    None => None,
                };
                Ok(json!({
                    "kavita": identity::password_sign_in(db, env, key.as_deref())?,
                    "oidc": provider.map(|p| json!({ "name": p.name })),
                    "linked": linked.map(|(at, signed)| json!({ "linkedAt": at, "signedInAt": signed })),
                }))
            })
        })
        .await;
    Ok(answer.map_or_else(|e| failure(&e), |body| private_json(StatusCode::OK, &body)))
}

/// `DELETE /api/v2/me/sign-in/oidc`: the reader unlinks their provider account.
pub(super) async fn unlink(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if !api.trusted(origin(request.headers())) {
        return Ok(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    let principal = match signed_in_reader(api, request.headers()).await {
        Err(Unknown) => return Err(request),
        Ok(Err(refused)) => return Ok(refused),
        Ok(Ok(principal)) => principal,
    };
    let done = api
        .db(move |store| store.write(|tx| oidc_sign_in::unlink(tx, &principal)))
        .await;
    Ok(match done {
        Ok(()) => {
            let mut reply = StatusCode::NO_CONTENT.into_response();
            private(reply.headers_mut());
            reply
        }
        Err(e) => failure(&e),
    })
}

/// `GET /api/v2/admin/sign-in`.
pub(super) async fn admin(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Err(refused) = owner(api, request.headers()).await {
        return Ok(refused);
    }
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    Ok(setup(api, key).await)
}

/// A request body Kotlin's `sourceRequest` reads into `T`, or its refusal.
async fn input<T: serde::de::DeserializeOwned>(request: Request, maximum: usize, code: &str) -> Result<T, Response> {
    let bytes = body(request, maximum).await?;
    serde_json::from_str(text(&bytes)?).map_err(|_| error(StatusCode::BAD_REQUEST, code))
}

/// `PUT /api/v2/admin/sign-in`: the owner's provider, checked with the provider before it is kept.
pub(super) async fn save(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return Ok(refused);
    }
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let change: identity::Change = match input(request, 16_384, "oidc_misconfigured").await {
        Ok(change) => change,
        Err(refused) => return Ok(refused),
    };
    let reader = api.clone();
    let opened = key.clone();
    let checked = api
        .db(move |store| store.read(|db| identity::check(db, &reader.config.identity, opened.as_deref(), change)))
        .await;
    let checked = match checked {
        Ok(Ok(checked)) => checked,
        Ok(Err(reason)) => {
            let status = if reason == "oidc_managed_by_environment" {
                StatusCode::CONFLICT
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            };
            return Ok(error(status, reason));
        }
        Err(e) => return Ok(failure(&e)),
    };
    // The provider must answer for this issuer before anyone relies on it.
    if let Err(refused) = Client::new(checked.settings.clone()).check().await {
        return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, refused.0));
    }
    let sealed = match (&checked.secret, &checked.settings.client_secret) {
        (identity::SecretChange::Set, Some(secret)) => {
            let Some(key) = &key else {
                return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "oidc_secret_unavailable"));
            };
            match key.encrypt(secret.as_bytes(), aad::OIDC_CLIENT_SECRET) {
                Ok(sealed) => Some(sealed),
                Err(e) => return Ok(super::support::internal(&e.to_string())),
            }
        }
        _ => None,
    };
    let saved = api
        .db(move |store| store.write(|tx| identity::save(tx, &checked, sealed.as_deref(), wordperch_accounts::now())))
        .await;
    if let Err(e) = saved {
        return Ok(failure(&e));
    }
    api.identity_changed().await;
    Ok(setup(api, key).await)
}

/// `DELETE /api/v2/admin/sign-in`.
pub(super) async fn remove(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return Ok(refused);
    }
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let reader = api.clone();
    let removed = api
        .db(move |store| store.write(|tx| identity::remove(tx, &reader.config.identity)))
        .await;
    match removed {
        Ok(Ok(())) => {}
        Ok(Err(reason)) => return Ok(error(StatusCode::CONFLICT, reason)),
        Err(e) => return Ok(failure(&e)),
    }
    api.identity_changed().await;
    Ok(setup(api, key).await)
}

/// `PUT /api/v2/admin/sign-in/password`.
pub(super) async fn password(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return Ok(refused);
    }
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let change: identity::PasswordChange = match input(request, 256, "invalid_request").await {
        Ok(change) => change,
        Err(refused) => return Ok(refused),
    };
    let reader = api.clone();
    let opened = key.clone();
    let set = api
        .db(move |store| {
            store.write(|tx| identity::set_password_sign_in(tx, &reader.config.identity, opened.as_deref(), change.on))
        })
        .await;
    match set {
        Ok(Ok(())) => {}
        Ok(Err(reason)) => return Ok(error(StatusCode::CONFLICT, reason)),
        Err(e) => return Ok(failure(&e)),
    }
    api.identity_changed().await;
    Ok(setup(api, key).await)
}

/// `PUT /api/v2/admin/sign-in/groups`.
pub(super) async fn groups(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
    if let Err(refused) = source_owner(api, request.headers()).await {
        return Ok(refused);
    }
    let Ok(key) = api.installation_key().await else {
        return Err(request);
    };
    let groups: Vec<identity::GroupPermissionInput> = match input(request, 65_536, "invalid_permissions").await {
        Ok(groups) => groups,
        Err(refused) => return Ok(refused),
    };
    let groups: Vec<identity::GroupPermission> = groups.into_iter().map(Into::into).collect();
    if !identity::groups_valid(&groups) {
        return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_permissions"));
    }
    let replaced = api
        .db(move |store| store.write(|tx| identity::replace_groups(tx, &groups, wordperch_accounts::now())))
        .await;
    if let Err(e) = replaced {
        return Ok(failure(&e));
    }
    api.identity_changed().await;
    Ok(setup(api, key).await)
}

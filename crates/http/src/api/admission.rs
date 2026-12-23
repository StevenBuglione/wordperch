use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_accounts_api::identity::Identity as _;
use wordperch_accounts_api::invitations::Invitations as _;
use wordperch_accounts_api::kavita::Kavita as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::source::SourceCalls as _;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts_api::{household, kavita};
use wordperch_core::utf16;
use wordperch_crypto::tink::Aead;
use wordperch_kavita_api::client::Client;

use super::Api;
use super::installation_key::{self, KeyState};
use super::sessions::reader_profile;
use super::support::{
    Cookie, body, cookie, cookie_first, error, failure, failure_after_private, library_failure, private_json, text,
};
use crate::Services;

const READER_COOKIE_SECONDS: i64 = 400 * 24 * 60 * 60;

pub(super) struct Ready<K> {
    upstream: Option<(K, Arc<Aead>)>,
    allow_new: bool,
    password: bool,
}

pub(super) async fn prepare<S: Services>(api: &Arc<Api<S>>) -> Ready<S::KavitaClient> {
    let allow_new = api.config.admit_readers;
    let unserved = Ready {
        upstream: None,
        allow_new,
        password: true,
    };
    if !api.serves_library().await {
        return unserved;
    }
    let Some(aead) = api.aead() else { return unserved };
    let environment = api.config.identity.clone();
    let key = Arc::clone(&aead);
    let found = api
        .db(move |store| {
            store.read(|db| -> wordperch_store::Result<_> {
                let base = S::LibrarySource::active(db)?.map(|source| source.origin);
                let password = S::AccountsIdentity::password_sign_in(db, &environment, Some(key.as_ref()))?;
                Ok((base, password))
            })
        })
        .await;
    let Ok((Some(base), password)) = found else {
        return unserved;
    };
    let Some(kavita) = api.kavita(&base) else {
        return unserved;
    };
    Ready {
        upstream: Some((kavita, aead)),
        allow_new,
        password,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    #[serde(default)]
    key: String,
    #[serde(default)]
    invitation: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

fn is_blank(s: &str) -> bool {
    s.chars().all(utf16::is_whitespace)
}

fn claim_shaped(s: &str) -> bool {
    s.len() == 43 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

struct Credentials {
    key: Option<String>,
    username: String,
    password: String,
    invitation: Option<String>,
}

fn credentials(text: &str) -> Result<Credentials, Response> {
    let input: Option<SignIn> = serde_json::from_str(text).ok();
    let username = input
        .as_ref()
        .and_then(|i| i.username.as_deref())
        .map_or("", utf16::trim)
        .to_owned();
    let password = input.as_ref().and_then(|i| i.password.clone()).unwrap_or_default();
    let with_password =
        input.as_ref().is_some_and(|i| is_blank(&i.key)) && (!username.is_empty() || !password.is_empty());
    if with_password
        && (!(1..=128).contains(&utf16::utf16_len(&username))
            || !(1..=256).contains(&utf16::utf16_len(&password))
            || username.chars().any(utf16::is_iso_control))
    {
        return Err(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_credentials_format"));
    }
    let invitation = input
        .as_ref()
        .and_then(|i| i.invitation.as_deref())
        .map(utf16::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if invitation.as_deref().is_some_and(|i| !claim_shaped(i)) {
        return Err(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_invitation_format"));
    }
    let key = (!with_password).then(|| input.as_ref().map_or("", |i| utf16::trim(&i.key)).to_owned());
    Ok(Credentials {
        key,
        username,
        password,
        invitation,
    })
}

pub(super) async fn sign_in<S: Services>(
    api: &Arc<Api<S>>,
    request: Request,
    ready: Ready<S::KavitaClient>,
) -> Response {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(origin) = origin.filter(|o| api.trusted(Some(o))) else {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    };
    let owner_token = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    let claimed = api.db(|store| store.read(S::AccountsOwner::name)).await;
    match (&ready.upstream, claimed) {
        (_, Err(e)) => return failure(&e),
        (Some(_), Ok(Some(_))) => {}
        _ => return error(StatusCode::SERVICE_UNAVAILABLE, "reader_unavailable"),
    }
    let Some((kavita, aead)) = ready.upstream else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "reader_unavailable");
    };
    let Credentials {
        key,
        username,
        password,
        invitation,
    } = match sent_credentials(request).await {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let owner = match api
        .db(move |store| {
            store.read(|db| S::AccountsOwner::for_session(db, owner_token.as_deref(), wordperch_store::now()))
        })
        .await
    {
        Ok(found) => found.is_some(),
        Err(e) => return failure(&e),
    };
    if invitation.is_none() && !owner && !ready.password {
        return error(StatusCode::FORBIDDEN, "password_sign_in_off");
    }
    let key = match (key, password) {
        (Some(key), _) => key,
        (None, password) => match kavita.login(&username, &password).await {
            Ok(key) => key,
            Err(e) => return library_failure(e.0),
        },
    };
    if !wordperch_kavita_api::is_key(&key) {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_key_format");
    }
    let account = match kavita.account(&key).await {
        Ok(account) => account,
        Err(e) => return library_failure(e.0),
    };
    let allow_new = ready.allow_new;
    let signed_in = api
        .db(move |store| {
            let now = wordperch_store::now();
            let token = store.write(|tx| {
                let account = kavita::Account {
                    id: &account.id,
                    name: &account.name,
                    created: &account.created,
                };
                let admission = kavita::Admission {
                    invitation: invitation.as_deref(),
                    owner,
                    open: allow_new,
                };
                S::AccountsKavita::sign_in(tx, &aead, &key, &account, admission, now)
            })?;
            let profile = reader_profile::<S>(store, &token, now)?;
            Ok((token, profile))
        })
        .await;
    match signed_in {
        Ok((token, profile)) => signed_in_reply(api, &token, &profile, &origin),
        Err(e) => failure(&e),
    }
}

async fn sent_credentials(request: Request) -> Result<Credentials, Response> {
    let bytes = body(request, 512).await?;
    credentials(text(&bytes)?)
}

pub(super) fn signed_in_reply<S: Services, T: Serialize>(
    api: &Api<S>,
    token: &str,
    profile: &T,
    origin: &str,
) -> Response {
    let cookie = Cookie {
        name: "wordperch-reader",
        value: token,
        max_age: READER_COOKIE_SECONDS,
        expires_epoch: false,
        path: api.cookie_path(),
        secure: origin.starts_with("https:"),
        same_site: "Strict",
    };
    cookie_first(private_json(StatusCode::OK, profile), &cookie)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Invite {
    upstream_name: String,
}

pub(super) async fn invite<S: Services>(api: &Arc<Api<S>>, request: Request) -> Result<Response, Request> {
    if !api.trusted(request.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok())) {
        return Ok(error(StatusCode::FORBIDDEN, "untrusted_origin"));
    }
    if !api.serves_library().await {
        return Ok(error(StatusCode::SERVICE_UNAVAILABLE, "reader_unavailable"));
    }
    let owner_token = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    let bytes = match body(request, 1024).await {
        Ok(bytes) => bytes,
        Err(refused) => return Ok(refused),
    };
    let text = match text(&bytes) {
        Ok(text) => text,
        Err(refused) => return Ok(refused),
    };
    let name = serde_json::from_str::<Invite>(text)
        .map_or_else(|_| String::new(), |i| utf16::trim(&i.upstream_name).to_owned());
    if !(1..=80).contains(&utf16::utf16_len(&name)) || name.chars().any(utf16::is_iso_control) {
        return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_reader_name"));
    }
    let invited = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_store::now();
                let connection = S::AccountsReader::active_connection(tx)?.unwrap_or_default();
                S::AccountsInvitations::invite(tx, owner_token.as_deref(), &connection, &name, now)
            })
        })
        .await;
    Ok(invited.map_or_else(
        |e| failure(&e),
        |invitation| private_json(StatusCode::CREATED, &invitation),
    ))
}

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

pub(super) async fn setup_progress<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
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

pub(super) async fn setup_change<S: Services>(api: &Arc<Api<S>>, request: Request) -> Response {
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
    let Ok(change) = serde_json::from_str::<household::Change>(text) else {
        return error(StatusCode::BAD_REQUEST, "invalid_setup_change");
    };
    let key = api.config.key_file.clone();
    let progress = api
        .db(move |store| {
            store.write(|tx| {
                Ok::<_, wordperch_store::Error>(SetupProgress {
                    household: S::AccountsHousehold::change(tx, &change)?,
                    key: installation_key::state(key.as_deref(), tx)?,
                })
            })
        })
        .await;
    progress.map_or_else(|e| failure_after_private(&e), |p| private_json(StatusCode::OK, &p))
}

//! Admitting readers (Kotlin `SessionRoutes` `POST /auth/kavita`, `SetupRoutes` invitations and the setup
//! checklist): a reader signs in with their Kavita account, the owner invites one, and setup tracks how far the
//! household has come.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::Deserialize;
use wordperch_accounts::{household, invitations, kavita, owner, reader};
use wordperch_crypto::tink::Aead;
use wordperch_domain::kotlin;
use wordperch_kavita::Kavita;

use super::Api;
use super::sessions::reader_profile;
use super::support::{
    Cookie, body, cookie, cookie_first, error, failure, failure_after_private, library_failure, private_json, text,
};

/// A reader's sign-in cookie lasts 400 days (`Store.READER_COOKIE_SECONDS`); the session behind it renews.
const READER_COOKIE_SECONDS: i64 = 400 * 24 * 60 * 60;

/// What a Kavita sign-in needs before Rust takes the request: the library's client and the installation key.
pub(super) struct Ready {
    /// `None` when no library is served.
    upstream: Option<(Kavita, Arc<Aead>)>,
    allow_new: bool,
    /// Whether password sign-in is on (`IdentitySetup.passwordSignIn`).
    password: bool,
}

/// What this sign-in finds, decided before the rate limit counts it. Without a served library, or when the store
/// can't be read, there is nothing to sign in to (503 `reader_unavailable`).
pub(super) async fn prepare(api: &Arc<Api>) -> Ready {
    let allow_new = api.config.admit_readers;
    let unserved = Ready {
        upstream: None,
        allow_new,
        password: true,
    };
    if !api.serves_library().await {
        return unserved;
    }
    // A served library has its key and client (`served.rs`).
    let Some(aead) = api.aead() else { return unserved };
    let environment = api.config.identity.clone();
    let key = aead.clone();
    let found = api
        .db(move |store| {
            store.read(|db| -> wordperch_accounts::Result<_> {
                let base: Option<String> = rusqlite::OptionalExtension::optional(db.query_row(
                    "SELECT c.base_url FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id WHERE a.singleton=1",
                    [],
                    |row| row.get(0),
                ))?;
                let password = wordperch_accounts::identity::password_sign_in(db, &environment, Some(key.as_ref()))?;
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

/// `SignInRequest`, read strictly; anything that doesn't parse counts as no request at all, as in Kotlin.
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
    s.chars().all(kotlin::is_whitespace)
}

fn claim_shaped(s: &str) -> bool {
    s.len() == 43 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// What a sign-in request carries: a key, or a username and password to trade for one; and an invitation.
struct Credentials {
    /// `None` when the key comes from the username and password.
    key: Option<String>,
    username: String,
    password: String,
    invitation: Option<String>,
}

/// Reads the request's credentials, checking their shape in Kotlin's order.
fn credentials(text: &str) -> Result<Credentials, Response> {
    let input: Option<SignIn> = serde_json::from_str(text).ok();
    let username = input
        .as_ref()
        .and_then(|i| i.username.as_deref())
        .map_or("", kotlin::trim)
        .to_owned();
    let password = input.as_ref().and_then(|i| i.password.clone()).unwrap_or_default();
    let with_password =
        input.as_ref().is_some_and(|i| is_blank(&i.key)) && (!username.is_empty() || !password.is_empty());
    if with_password
        && (!(1..=128).contains(&kotlin::utf16_len(&username))
            || !(1..=256).contains(&kotlin::utf16_len(&password))
            || username.chars().any(kotlin::is_iso_control))
    {
        return Err(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_credentials_format"));
    }
    let invitation = input
        .as_ref()
        .and_then(|i| i.invitation.as_deref())
        .map(kotlin::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if invitation.as_deref().is_some_and(|i| !claim_shaped(i)) {
        return Err(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_invitation_format"));
    }
    let key = (!with_password).then(|| input.as_ref().map_or("", |i| kotlin::trim(&i.key)).to_owned());
    Ok(Credentials {
        key,
        username,
        password,
        invitation,
    })
}

/// `POST /api/v2/auth/kavita`.
pub(super) async fn sign_in(api: &Arc<Api>, request: Request, ready: Ready) -> Response {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(origin) = origin.filter(|o| api.trusted(Some(o))) else {
        return error(StatusCode::FORBIDDEN, "untrusted_origin");
    };
    let owner_token = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    let claimed = api.db(|store| store.read(owner::name)).await;
    match (&ready.upstream, claimed) {
        (_, Err(e)) => return failure(&e),
        (Some(_), Ok(Some(_))) => {}
        _ => return error(StatusCode::SERVICE_UNAVAILABLE, "reader_unavailable"),
    }
    let Some((kavita, aead)) = ready.upstream else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "reader_unavailable");
    };
    let bytes = match body(request, 512).await {
        Ok(bytes) => bytes,
        Err(refused) => return refused,
    };
    let text = match text(&bytes) {
        Ok(text) => text,
        Err(refused) => return refused,
    };
    let Credentials {
        key,
        username,
        password,
        invitation,
    } = match credentials(text) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let owner = match api
        .db(move |store| store.read(|db| owner::for_session(db, owner_token.as_deref(), wordperch_accounts::now())))
        .await
    {
        Ok(found) => found.is_some(),
        Err(e) => return failure(&e),
    };
    // With password sign-in off, readers use the owner's provider; an invitation still admits a new reader once,
    // and the owner's own browser can always reach its account.
    if invitation.is_none() && !owner && !ready.password {
        return error(StatusCode::FORBIDDEN, "password_sign_in_off");
    }
    // A username and password are traded for the account's key right away and then forgotten.
    let key = match (key, password) {
        (Some(key), _) => key,
        (None, password) => match kavita.login(&username, &password).await {
            Ok(key) => key,
            Err(e) => return library_failure(e.0),
        },
    };
    if !wordperch_kavita::is_key(&key) {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_key_format");
    }
    let account = match kavita.account(&key).await {
        Ok(account) => account,
        Err(e) => return library_failure(e.0),
    };
    let allow_new = ready.allow_new;
    let signed_in = api
        .db(move |store| {
            let now = wordperch_accounts::now();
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
                kavita::sign_in(tx, &aead, &key, &account, admission, now)
            })?;
            let profile = reader_profile(store, &token, now)?;
            Ok((token, profile))
        })
        .await;
    match signed_in {
        Ok((token, profile)) => {
            let cookie = Cookie {
                name: "wordperch-reader",
                value: &token,
                max_age: READER_COOKIE_SECONDS,
                expires_epoch: false,
                path: api.cookie_path(),
                secure: origin.starts_with("https:"),
                same_site: "Strict",
            };
            cookie_first(private_json(StatusCode::OK, &profile), &cookie)
        }
        Err(e) => failure(&e),
    }
}

/// `InviteReaderRequest`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Invite {
    upstream_name: String,
}

/// `POST /api/v2/admin/reader-invitations`. The name is checked before who is asking, as in Kotlin.
pub(super) async fn invite(api: &Arc<Api>, request: Request) -> Result<Response, Request> {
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
        .map_or_else(|_| String::new(), |i| kotlin::trim(&i.upstream_name).to_owned());
    if !(1..=80).contains(&kotlin::utf16_len(&name)) || name.chars().any(kotlin::is_iso_control) {
        return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_reader_name"));
    }
    let invited = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_accounts::now();
                let connection = reader::active_connection(tx)?.unwrap_or_default();
                invitations::invite(tx, owner_token.as_deref(), &connection, &name, now)
            })
        })
        .await;
    Ok(invited.map_or_else(
        |e| failure(&e),
        |invitation| private_json(StatusCode::CREATED, &invitation),
    ))
}

async fn owner_session(api: &Arc<Api>, token: Option<String>) -> Result<(), Response> {
    let found = api
        .db(move |store| store.read(|db| owner::for_session(db, token.as_deref(), wordperch_accounts::now())))
        .await;
    match found {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(error(StatusCode::FORBIDDEN, "owner_required")),
        Err(e) => Err(failure(&e)),
    }
}

/// `GET /api/v2/admin/setup`.
pub(super) async fn setup_progress(api: &Arc<Api>, request: Request) -> Response {
    let token = cookie(request.headers(), "wordperch-owner").map(str::to_owned);
    if let Err(refused) = owner_session(api, token).await {
        return refused;
    }
    let progress = api.db(|store| store.write(|tx| household::progress(tx))).await;
    // Kotlin made the reply private first, so a failure repeats those headers.
    progress.map_or_else(|e| failure_after_private(&e), |p| private_json(StatusCode::OK, &p))
}

/// `POST /api/v2/admin/setup`.
pub(super) async fn setup_change(api: &Arc<Api>, request: Request) -> Response {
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
    let progress = api
        .db(move |store| store.write(|tx| household::change(tx, &change)))
        .await;
    progress.map_or_else(|e| failure_after_private(&e), |p| private_json(StatusCode::OK, &p))
}

//! Connecting the first library and replacing its source (Kotlin `install/SetupRoutes.kt` with
//! `library/LibrarySetup.kt`): `POST /admin/library`, `POST /admin/library/replacement/preview` and
//! `POST /admin/library/replacement/activate`.
//!
//! Each route refuses in Kotlin's order and makes its reply private before setup starts, so every refusal after that
//! carries the private headers twice. Kavita is asked what Kotlin asks, in the same order: the account behind the
//! owner's key (and its installation, for an administrator), then its libraries and, when connecting, its newest series.
//!
//! Kotlin serves the library through an object it builds in memory (S5). Connecting a library Kotlin doesn't serve yet,
//! and activating a replacement, are followed by hook `library`, whose rebuild is what Kotlin's own setup does; the
//! reply waits for it.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wordperch_accounts::{Error, household};
use wordperch_domain::kotlin;
use wordperch_kavita::Kavita;
use wordperch_library::source::{self, Reviewed};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, trusted, untrusted};
use super::support::{cookie, error, library_failure, private};

/// One library setup route.
#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Connect,
    Preview,
    Activate,
}

/// `local` is the path after `/api/v2/`; every route is a `POST`.
pub(super) fn route(local: &str) -> Option<Route> {
    match local {
        "admin/library" => Some(Route::Connect),
        "admin/library/replacement/preview" => Some(Route::Preview),
        "admin/library/replacement/activate" => Some(Route::Activate),
        _ => None,
    }
}

/// Answers a library setup route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Connect => connect(api, &mut call).await,
        Route::Preview => preview(api, &mut call).await,
        Route::Activate => activate(api, &mut call).await,
    };
    finish(call, Private::Before, result)
}

/// `LibraryConfiguration`, read strictly.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    origin: String,
    #[serde(rename = "authKey")]
    auth_key: String,
}

/// `SourceReplacementInput`, read strictly.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    #[serde(rename = "reviewId")]
    review_id: String,
    #[serde(rename = "authKey")]
    auth_key: String,
}

/// `LibraryConfigured`.
#[derive(Serialize)]
struct Connected {
    version: String,
    configured: bool,
    found: household::Found,
}

#[derive(Serialize)]
struct Activated {
    generation: i64,
}

/// A refusal made before the reply is private.
fn refuse(status: StatusCode, code: &str) -> Stop {
    Stop::Reply(error(status, code))
}

/// A failure after the reply was made private.
fn fail(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// Kotlin's `LibraryFailure` handler, after the reply was made private.
fn upstream(failure: wordperch_kavita::Failure) -> Stop {
    let mut reply = library_failure(failure.0);
    private(reply.headers_mut());
    Stop::Reply(reply)
}

/// The origin's length and the key's shape, checked before setup starts (422 `invalid_library_configuration`).
fn checked(input: &Configuration) -> Result<String, Stop> {
    let key = kotlin::trim(&input.auth_key);
    if kotlin::utf16_len(&input.origin) > 768 || !wordperch_kavita::is_key(key) {
        return Err(refuse(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_library_configuration",
        ));
    }
    Ok(key.to_owned())
}

/// Kotlin's `sourceOwner` for a browser: a trusted origin, then the owner's session, whose token is returned.
async fn source_owner(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await?;
    Ok(cookie(&parts.headers, super::keys::OWNER_COOKIE)
        .unwrap_or_default()
        .to_owned())
}

/// `LibrarySetup.parse`: the address checked as Kotlin's `Kavita.parse` checks it.
fn parsed(api: &Api, origin: &str) -> Result<String, Stop> {
    source::origin(origin, api.config.identity.allow_http).ok_or(fail("invalid_kavita_origin"))
}

/// A client for `base`, trusting only the installation's CA bundle for HTTPS (`LibrarySetup.trust`).
fn client(api: &Api, base: &str) -> Result<Kavita, Stop> {
    Kavita::new(base, api.config.kavita_ca.as_deref()).map_err(|_| fail("invalid_kavita_ca"))
}

/// `LibrarySetup.encryptionKey`: the installation key must load, each time it is needed.
fn key_loads(api: &Api) -> Result<(), Stop> {
    let loads = api
        .config
        .key_file
        .as_deref()
        .is_some_and(|path| wordperch_crypto::tink::read_key(path).is_ok());
    if loads {
        Ok(())
    } else {
        Err(fail("installation_key_required"))
    }
}

/// `administratorInstallation`: the key must be an administrator's, whose installation is known.
async fn administrator(kavita: &Kavita, key: &str) -> Result<(String, String), Stop> {
    let installation = kavita.installation(key).await.map_err(upstream)?;
    if !installation.administrator {
        return Err(fail("kavita_admin_required"));
    }
    let id = installation
        .install_id
        .ok_or_else(|| upstream(wordperch_kavita::Failure("upstream_contract")))?;
    Ok((id, installation.version))
}

/// Asks Kotlin to serve the libraries as the database now lists them, as its own setup does.
async fn rebuild(api: &Api) -> bool {
    api.home.libraries_changed();
    api.upstream.invalidate(&json!({ "scopes": ["library"] })).await
}

/// `POST /admin/library`: checks the owner's key with Kavita, makes the address the first library (or records its
/// installation), and keeps what the key could see for setup's Preview.
async fn connect(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    let origin = call.parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if !api.trusted(origin) {
        return Err(untrusted());
    }
    owner(api, &call.parts).await?;
    let input: Configuration = call.json(2_048, "invalid_library_configuration").await?;
    let key = checked(&input)?;
    // Whether a library is served decides whether Kotlin must build one; asked before anything changes.
    let served = api.serves_library().await;
    let _setup = api.library_setup.lock().await;
    let base = parsed(api, &input.origin)?;
    let existing = api.db(|store| store.read(|db| Ok(source::active(db)?))).await?;
    if existing.as_ref().is_some_and(|e| e.origin != base) {
        return Err(fail("kavita_origin_already_bound"));
    }
    key_loads(api)?;
    let kavita = client(api, &base)?;
    let installation = kavita.installation(&key).await.map_err(upstream)?;
    let found = kavita.found(&key).await.map_err(upstream)?;
    let existing = existing.map(|e| e.id);
    let install_id = installation.install_id.clone();
    api.db(move |store| store.write(|tx| source::connect(tx, existing.as_deref(), &base, install_id.as_deref())))
        .await?;
    if !served {
        rebuild(api).await;
    }
    let found = household::Found {
        libraries: found.libraries,
        books: found.books,
        titles: found.titles,
    };
    let kept = found.clone();
    api.db(move |store| store.write(|tx| household::record_found(tx, &kept)))
        .await?;
    Ok(ok(&Connected {
        version: installation.version,
        configured: true,
        found,
    }))
}

/// `POST /admin/library/replacement/preview`: checks an administrator's key at the new address and keeps a review
/// of the replacement for ten minutes.
async fn preview(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    let token = source_owner(api, &call.parts).await?;
    let input: Configuration = call.json(2_048, "invalid_library_configuration").await?;
    let key = checked(&input)?;
    let _setup = api.library_setup.lock().await;
    let base = parsed(api, &input.origin)?;
    let kavita = client(api, &base)?;
    let (install_id, version) = administrator(&kavita, &key).await?;
    let libraries = kavita.library_names(&key).await.map_err(upstream)?.len();
    let preview = api
        .db(move |store| {
            let next = Reviewed {
                origin: &base,
                install_id: &install_id,
                version: &version,
                libraries,
            };
            store.write(|tx| source::review(tx, &token, &next, wordperch_accounts::now()))
        })
        .await?;
    Ok(ok(&preview))
}

/// Kotlin's `uuidFormat`: a lower-case UUID.
fn uuid_shaped(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

/// `POST /admin/library/replacement/activate`: checks the reviewed installation is still the one at its address,
/// then replaces the source and signs everyone out of the old one.
async fn activate(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    let token = source_owner(api, &call.parts).await?;
    let input: Replacement = call.json(2_048, "invalid_library_configuration").await?;
    let key = kotlin::trim(&input.auth_key).to_owned();
    if !uuid_shaped(&input.review_id) || !wordperch_kavita::is_key(&key) {
        return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_source_review"));
    }
    let _setup = api.library_setup.lock().await;
    let (owner_token, id) = (token.clone(), input.review_id.clone());
    let review = api
        .db(move |store| store.read(|db| source::reviewed(db, &owner_token, &id, wordperch_accounts::now())))
        .await?;
    let base = parsed(api, &review.origin)?;
    let kavita = client(api, &base)?;
    key_loads(api)?;
    let (verified, _) = administrator(&kavita, &key).await?;
    if review.install_id != verified {
        return Err(fail("source_review_target_changed"));
    }
    let id = input.review_id;
    let generation = api
        .db(move |store| store.write(|tx| source::activate(tx, &token, &id, wordperch_accounts::now())))
        .await?;
    rebuild(api).await;
    Ok(ok(&Activated { generation }))
}

use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_accounts_api::owner::Owner as _;
use wordperch_library_api::source::SourceCalls as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts_api::household;
use wordperch_core::utf16;
use wordperch_kavita_api::client::Client;
use wordperch_library_api::offline::PLUGIN_OFF;
use wordperch_library_api::source::Reviewed;
use wordperch_plugins_api::host::KAVITA;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, owner, trusted, untrusted};
use super::support::{cookie, error, library_failure, private};
use crate::Services;

#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Connect,
    Preview,
    Activate,
}

pub(super) fn route(local: &str) -> Option<Route> {
    match local {
        "admin/library" => Some(Route::Connect),
        "admin/library/replacement/preview" => Some(Route::Preview),
        "admin/library/replacement/activate" => Some(Route::Activate),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Connect => connect(api, &mut call).await,
        Route::Preview => preview(api, &mut call).await,
        Route::Activate => activate(api, &mut call).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    origin: String,
    #[serde(rename = "authKey")]
    auth_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    #[serde(rename = "reviewId")]
    review_id: String,
    #[serde(rename = "authKey")]
    auth_key: String,
}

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

fn refuse(status: StatusCode, code: &str) -> Stop {
    Stop::Reply(error(status, code))
}

fn fail(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

fn upstream(failure: wordperch_kavita_api::Failure) -> Stop {
    let mut reply = library_failure(failure.0);
    private(reply.headers_mut());
    Stop::Reply(reply)
}

fn checked(input: &Configuration) -> Result<String, Stop> {
    let key = utf16::trim(&input.auth_key);
    if utf16::utf16_len(&input.origin) > 768 || !wordperch_kavita_api::is_key(key) {
        return Err(refuse(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_library_configuration",
        ));
    }
    Ok(key.to_owned())
}

async fn source_owner<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner(api, parts).await?;
    Ok(cookie(&parts.headers, super::keys::OWNER_COOKIE)
        .unwrap_or_default()
        .to_owned())
}

fn parsed<S: Services>(api: &Api<S>, origin: &str) -> Result<String, Stop> {
    S::LibrarySource::origin(origin, api.config.identity.allow_http).ok_or(fail("invalid_kavita_origin"))
}

async fn client<S: Services>(api: &Arc<Api<S>>, base: &str) -> Result<S::KavitaClient, Stop> {
    if super::marketplace::need(api, KAVITA).await.is_some() {
        return Err(fail(PLUGIN_OFF));
    }
    S::KavitaClient::new(base, api.config.kavita_ca.as_deref()).map_err(|_| fail("invalid_kavita_ca"))
}

fn key_loads<S: Services>(api: &Api<S>) -> Result<(), Stop> {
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

async fn administrator(kavita: &impl Client, key: &str) -> Result<(String, String), Stop> {
    let installation = kavita.installation(key).await.map_err(upstream)?;
    if !installation.administrator {
        return Err(fail("kavita_admin_required"));
    }
    let id = installation
        .install_id
        .ok_or_else(|| upstream(wordperch_kavita_api::Failure("upstream_contract")))?;
    Ok((id, installation.version))
}

fn rebuild<S: Services>(api: &Api<S>) {
    api.home.libraries_changed();
}

async fn connect<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let origin = call.parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if !api.trusted(origin) {
        return Err(untrusted());
    }
    owner(api, &call.parts).await?;
    let input: Configuration = call.json(2_048, "invalid_library_configuration").await?;
    let key = checked(&input)?;
    let served = api.serves_library().await;
    let _setup = api.library_setup.lock().await;
    let base = parsed(api, &input.origin)?;
    let existing = api
        .db(|store| store.read(|db| Ok(S::LibrarySource::active(db)?)))
        .await?;
    if existing.as_ref().is_some_and(|e| e.origin != base) {
        return Err(fail("kavita_origin_already_bound"));
    }
    key_loads(api)?;
    let kavita = client(api, &base).await?;
    let installation = kavita.installation(&key).await.map_err(upstream)?;
    let found = kavita.found(&key).await.map_err(upstream)?;
    let existing = existing.map(|e| e.id);
    let install_id = installation.install_id.clone();
    api.db(move |store| {
        store.write(|tx| S::LibrarySource::connect(tx, existing.as_deref(), &base, install_id.as_deref()))
    })
    .await?;
    if !served {
        rebuild(api);
    }
    let found = household::Found {
        libraries: found.libraries,
        books: found.books,
        titles: found.titles,
    };
    let kept = found.clone();
    api.db(move |store| store.write(|tx| S::AccountsHousehold::record_found(tx, &kept)))
        .await?;
    Ok(ok(&Connected {
        version: installation.version,
        configured: true,
        found,
    }))
}

async fn preview<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let token = source_owner(api, &call.parts).await?;
    let input: Configuration = call.json(2_048, "invalid_library_configuration").await?;
    let key = checked(&input)?;
    let _setup = api.library_setup.lock().await;
    let base = parsed(api, &input.origin)?;
    let kavita = client(api, &base).await?;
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
            store.write(|tx| {
                let now = wordperch_store::now();
                owner_signed_in::<S>(tx, &token, now)?;
                S::LibrarySource::review(tx, &token, &next, now)
            })
        })
        .await?;
    Ok(ok(&preview))
}

fn owner_signed_in<S: Services>(
    db: &<wordperch_store::Sqlite as wordperch_core::db::Db>::Conn,
    token: &str,
    now: i64,
) -> wordperch_store::Result<()> {
    match S::AccountsOwner::for_session(db, Some(token), now)? {
        Some(_) => Ok(()),
        None => Err(Error::Failure("owner_required")),
    }
}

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

async fn activate<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let token = source_owner(api, &call.parts).await?;
    let input: Replacement = call.json(2_048, "invalid_library_configuration").await?;
    let key = utf16::trim(&input.auth_key).to_owned();
    if !uuid_shaped(&input.review_id) || !wordperch_kavita_api::is_key(&key) {
        return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_source_review"));
    }
    let _setup = api.library_setup.lock().await;
    let (owner_token, id) = (token.clone(), input.review_id.clone());
    let review = api
        .db(move |store| {
            store.read(|db| {
                let now = wordperch_store::now();
                owner_signed_in::<S>(db, &owner_token, now)?;
                S::LibrarySource::reviewed(db, &owner_token, &id, now)
            })
        })
        .await?;
    let base = parsed(api, &review.origin)?;
    let kavita = client(api, &base).await?;
    key_loads(api)?;
    let (verified, _) = administrator(&kavita, &key).await?;
    if review.install_id != verified {
        return Err(fail("source_review_target_changed"));
    }
    let id = input.review_id;
    let generation = api
        .db(move |store| {
            store.write(|tx| {
                let now = wordperch_store::now();
                owner_signed_in::<S>(tx, &token, now)?;
                S::LibrarySource::activate(tx, &token, &id, now)
            })
        })
        .await?;
    rebuild(api);
    Ok(ok(&Activated { generation }))
}

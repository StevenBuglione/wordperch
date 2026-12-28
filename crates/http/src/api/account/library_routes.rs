use std::sync::Arc;
use wordperch_accounts_api::{
    local::Local as _,
    upstream::{Binding, Upstream as _},
};
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::members::Members as _;
use wordperch_library_api::offline::Offline as _;
use wordperch_library_api::source::SourceCalls as _;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_core::utf16;
use wordperch_store::Error;

use super::super::{Api, changes};
use super::{Call, Private, Stop, ok, reader_session, token, trusted, untrusted};
use crate::Services;

#[derive(Debug, Clone)]
pub(in crate::api) enum Route {
    List,
    Link(String),
    Unlink(String),
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    route: Route,
) -> (Private, Result<Response, Stop>) {
    match route {
        Route::List => (Private::After, library_accounts(api, &call.parts).await),
        Route::Link(key) => (Private::After, link_library(api, call, key).await),
        Route::Unlink(key) => (Private::After, unlink_library(api, &call.parts, key).await),
    }
}

async fn library_accounts<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let session = reader_session::<S>(parts);
    let token = if session.is_some() {
        session
    } else {
        token(api, parts, false).await?.map(|token| token.to_string())
    };
    let rows = api
        .db(move |store| {
            store.read(|db| {
                let grant = S::AccountsLocal::profile(db, token.as_deref(), wordperch_store::now())?;
                S::AccountsUpstream::members(db, &grant.id)
            })
        })
        .await?;
    Ok(ok(&serde_json::json!({"libraries":rows})))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    secret: String,
    #[serde(default)]
    label: Option<String>,
}

async fn link_library<S: Services>(api: &Arc<Api<S>>, call: &mut Call, key: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: Credential = call.json(8_192 + 512, "invalid_credential").await?;
    if utf16::utf16_len(utf16::trim(&input.secret)) < 8 {
        return Err(Stop::Fail(Error::Failure("invalid_credential")));
    }
    let token = token(api, &call.parts, false).await?;
    let credential = zeroize::Zeroizing::new(input.secret);
    let token_copy = token.clone();
    let (principal, source, base) = api
        .db(move |store| {
            store.read(|db| {
                let grant = S::AccountsLocal::profile(db, token_copy.as_deref(), wordperch_store::now())?;
                if !S::AccountsLocal::enrolled(db, &grant.id)?
                    || !S::AccountsUpstream::members(db, &grant.id)?.iter().any(|m| m.id == key)
                {
                    return Err(Error::Failure("library_not_found"));
                }
                let source = format!("member-{key}");
                let base = S::LibrarySource::base_url(db, &source)?.ok_or(Error::Failure("library_not_found"))?;
                Ok((grant.id, source, base))
            })
        })
        .await?;
    let client = crate::api::catalog::connection(api, &source, Some(base.clone()))
        .await
        .map_err(|why| Stop::Fail(Error::Failure(why.or("library_not_found"))))?;
    let account = client.linked(credential.trim()).await.map_err(|f| Stop::Library(f.0))?;
    let aead = api
        .aead()
        .ok_or(Stop::Fail(Error::Failure("installation_key_required")))?;
    let reader = principal.clone();
    api.db(move |store| {
        store.write(|tx| {
            let now = wordperch_store::now();
            let grant = S::AccountsLocal::profile(tx, token.as_deref(), now)?;
            if grant.id != principal || S::LibrarySource::base_url(tx, &source)?.as_deref() != Some(&base) {
                return Err(Error::Failure("sign_in_required"));
            }
            S::LibraryOffline::forget_reader(tx, &grant.id)?;
            S::AccountsUpstream::bind(
                tx,
                &aead,
                &principal,
                Binding {
                    source: &source,
                    upstream: &account.id,
                    name: &account.name,
                    created: &account.created_at,
                    secret: &credential,
                    label: input.label.as_deref(),
                },
                now,
            )
        })
    })
    .await?;
    api.home.libraries_changed();
    changes::by(&reader);
    library_accounts(api, &call.parts).await
}

async fn unlink_library<S: Services>(api: &Arc<Api<S>>, parts: &Parts, key: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, false).await?;
    let reader = api
        .db(move |store| {
            let now = wordperch_store::now();
            store.write(|tx| {
                let grant = S::AccountsLocal::profile(tx, token.as_deref(), now)?;
                S::LibraryMembers::unlink_account(tx, &grant.id, &key, now)?;
                Ok(grant.id)
            })
        })
        .await?;
    api.home.libraries_changed();
    changes::by(&reader);
    library_accounts(api, parts).await
}

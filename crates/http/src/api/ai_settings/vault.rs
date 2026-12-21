use std::sync::Arc;
use wordperch_accounts_api::kavita::Kavita as _;
use wordperch_accounts_api::local::Local as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::vault::Vault as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::source::SourceCalls as _;

use axum::http::request::Parts;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts_api::{kavita, vault};
use wordperch_core::utf16;
use wordperch_store::{Error, now};

use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Private, Stop, early, id_in, no_content, ok, token, trusted, untrusted};
use crate::api::support::library_failure;

type Answer = (Private, Result<Response, Stop>);

const MIN_SECRET: usize = 8;
const MAX_BODY: usize = 8192 + 512;

#[derive(Serialize)]
struct SlotView {
    kind: &'static str,
    provider: &'static str,
    method: &'static str,
    title: &'static str,
}

#[derive(Serialize)]
struct List {
    slots: Vec<SlotView>,
    credentials: Vec<vault::Status>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    secret: String,
    #[serde(default)]
    label: Option<String>,
}

async fn principal<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<String, Stop> {
    if !display {
        return super::super::account::personal(api, parts, false, false, |_, g, _| Ok(g.id.clone())).await;
    }
    let token = token(api, parts, display).await?;
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), display, now()))
        .await?;
    Ok(grant.id)
}

pub(super) async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Answer {
    let answer = async {
        let principal = principal(api, parts, display).await?;
        let credentials = api
            .db(move |store| store.read(|db| S::AccountsVault::statuses(db, &principal, now())))
            .await?;
        let primary = api.serves_library().await;
        let slots = vault::SLOTS
            .into_iter()
            .filter(|s| s.reader_linked && (primary || *s != vault::KAVITA))
            .map(|s| SlotView {
                kind: s.kind,
                provider: s.provider,
                method: s.method,
                title: s.title,
            })
            .collect();
        Ok(ok(&List { slots, credentials }))
    };
    (Private::After, answer.await)
}

pub(super) async fn link<S: Services>(api: &Arc<Api<S>>, call: &mut Call, kind: &str, provider: &str) -> Answer {
    let answer = async {
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let principal = principal(api, &call.parts, false).await?;
        let slot = S::AccountsVault::fixed(kind, provider)
            .filter(|s| s.reader_linked)
            .ok_or(Stop::Fail(Error::Failure("credential_slot_not_found")))?;
        let input: Input = super::object(call, MAX_BODY, "invalid_credential").await?;
        let (secret, label) = (zeroize::Zeroizing::new(input.secret), input.label);
        if utf16::utf16_len(utf16::trim(&secret)) < MIN_SECRET {
            return Err(Stop::Fail(Error::Failure("invalid_credential")));
        }
        if slot == vault::KAVITA {
            let key = zeroize::Zeroizing::new(utf16::trim(&secret).to_owned());
            return Ok(ok(&relink_kavita(api, &call.parts, key).await?));
        }
        S::AccountsVault::checked(slot, &secret, label.as_deref())?;
        let aead = api.aead().ok_or(Stop::Fail(Error::Failure("reader_unavailable")))?;
        let status = api
            .db(move |store| {
                let now = now();
                store.write(|tx| {
                    let entry = vault::Entry {
                        slot,
                        secret: &secret,
                        label: label.as_deref(),
                    };
                    S::AccountsVault::link_labelled(tx, &aead, &principal, entry, now)
                })?;
                status_of::<S>(store, &principal, slot, now)
            })
            .await?;
        Ok(ok(&status))
    };
    (Private::After, answer.await)
}

fn status_of<S: Services>(
    store: &wordperch_store::Store,
    principal: &str,
    slot: vault::Slot,
    now: i64,
) -> wordperch_store::Result<vault::Status> {
    let statuses = store.read(|db| S::AccountsVault::statuses(db, principal, now))?;
    statuses
        .into_iter()
        .find(|s| s.kind == slot.kind && s.provider == slot.provider)
        .ok_or(Error::Internal(wordperch_core::thrown::NO_MATCH))
}

async fn relink_kavita<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    key: zeroize::Zeroizing<String>,
) -> Result<vault::Status, Stop> {
    let token = token(api, parts, false).await?;
    let (grant, connection, base) = api
        .db(move |store| {
            store.read(|db| {
                let grant = S::AccountsLocal::profile(db, token.as_deref(), now())?;
                let connection =
                    S::AccountsReader::active_connection(db)?.ok_or(Error::Failure("credential_slot_not_found"))?;
                let base = S::LibrarySource::base_url(db, &connection)?;
                Ok((grant, connection, base))
            })
        })
        .await?;
    let client = base
        .and_then(|b| api.kavita(&b))
        .ok_or_else(crate::api::served::unavailable)?;
    let account = match client.account(&key).await {
        Ok(account) => account,
        Err(wordperch_kavita_api::Failure("upstream_key_rejected")) => {
            return Err(Stop::Fail(Error::Failure("invalid_credential")));
        }
        Err(refused) => return Err(Stop::Reply(library_failure(refused.0))),
    };
    let aead = api.aead().ok_or(Stop::Fail(Error::Failure("reader_unavailable")))?;
    Ok(api
        .db(move |store| {
            let now = now();
            let link = kavita::VerifiedLink {
                connection: &connection,
                account: kavita::Account {
                    id: &account.id,
                    name: &account.name,
                    created: &account.created,
                },
                key: &key,
            };
            store.write(|tx| S::AccountsKavita::attach(tx, &aead, &grant, link, now))?;
            status_of::<S>(store, &grant.id, vault::KAVITA, now)
        })
        .await?)
}

pub(super) async fn unlink<S: Services>(api: &Arc<Api<S>>, parts: &Parts, handle: String) -> Answer {
    let answer = async {
        if !trusted(api, parts) {
            return Err(untrusted());
        }
        let principal = principal(api, parts, false).await?;
        early(id_in(&handle, 1..=64, "credential_not_found"))?;
        let (p, h) = (principal.clone(), handle.clone());
        let slot = api
            .db(move |store| store.read(|db| S::AccountsVault::slot_of(db, &p, &h)))
            .await?;
        let is_kavita =
            slot.is_some_and(|(kind, provider)| kind == vault::KAVITA.kind && provider == vault::KAVITA.provider);
        api.db(move |store| store.write(|tx| forget::<S>(tx, is_kavita, &principal, &handle)))
            .await?;
        Ok(no_content())
    };
    (Private::After, answer.await)
}

fn forget<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    is_kavita: bool,
    principal: &str,
    handle: &str,
) -> wordperch_store::Result<()> {
    if is_kavita {
        S::AccountsKavita::unlink(tx, principal, handle, now())
    } else {
        S::AccountsVault::remove(tx, principal, handle, now())
    }
}

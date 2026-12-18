//! A reader's own secrets (Kotlin `vault/VaultRoutes.kt`): list, link or replace, and remove. Answers carry a handle
//! and a state, never a value, and nothing here logs a secret. The Kavita key is checked with Kavita before it is
//! linked (it must be the same account's), and removing it signs the reader out everywhere.

use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, kavita, now, reader as accounts, upstream, vault};
use wordperch_domain::kotlin;

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, early, id_in, no_content, ok, token, trusted, untrusted};
use crate::api::support::library_failure;

type Answer = (Private, Result<Response, Stop>);

/// The shortest secret a reader may paste.
const MIN_SECRET: usize = 8;
/// `CredentialVault.MAX_SECRET`, and room for the rest of the body.
const MAX_BODY: usize = 8192 + 512;

/// A slot a reader may link (`CredentialSlot`).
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

/// `CredentialInput`: never echoed back, never printed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    secret: String,
    #[serde(default)]
    label: Option<String>,
}

/// `active().readerId(cookie)` or, for a TV, `displayReaderId`: every refusal comes before the reply is private.
async fn principal(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<String, Stop> {
    let token = token(api, parts, display).await?;
    let grant = api
        .db(move |store| accounts::signed_in(store, token.as_deref(), display, now()))
        .await?;
    Ok(grant.id)
}

/// `GET /me/credentials` and the TV's `GET /display/me/credentials`, which shows the list without changing it.
pub(super) async fn list(api: &Arc<Api>, parts: &Parts, display: bool) -> Answer {
    let answer = async {
        let principal = principal(api, parts, display).await?;
        let credentials = api
            .db(move |store| store.read(|db| vault::statuses(db, &principal, now())))
            .await?;
        let slots = vault::SLOTS
            .into_iter()
            .filter(|s| s.reader_linked)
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

/// `PUT /me/credentials/{kind}/{provider}`: links a secret in a slot a reader may paste into, or replaces it there
/// under the same handle.
pub(super) async fn link(api: &Arc<Api>, call: &mut Call, kind: &str, provider: &str) -> Answer {
    let answer = async {
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let principal = principal(api, &call.parts, false).await?;
        let slot = vault::fixed(kind, provider)
            .filter(|s| s.reader_linked)
            .ok_or(Stop::Fail(Error::Failure("credential_slot_not_found")))?;
        let input: Input = super::object(call, MAX_BODY, "invalid_credential").await?;
        let (secret, label) = (zeroize::Zeroizing::new(input.secret), input.label);
        if kotlin::utf16_len(kotlin::trim(&secret)) < MIN_SECRET {
            return Err(Stop::Fail(Error::Failure("invalid_credential")));
        }
        if slot == vault::KAVITA {
            let key = zeroize::Zeroizing::new(kotlin::trim(&secret).to_owned());
            return Ok(ok(&relink_kavita(api, &call.parts, key).await?));
        }
        vault::checked(slot, &secret, label.as_deref())?;
        let aead = api.aead().ok_or(Stop::Fail(Error::Failure("reader_unavailable")))?;
        let status = api
            .db(move |store| {
                let now = now();
                store.write(|tx| vault::link_labelled(tx, &aead, &principal, slot, &secret, label.as_deref(), now))?;
                status_of(store, &principal, slot, now)
            })
            .await?;
        Ok(ok(&status))
    };
    (Private::After, answer.await)
}

/// `statuses(principal).single { … }` for `slot`.
fn status_of(
    store: &wordperch_store::Store,
    principal: &str,
    slot: vault::Slot,
    now: i64,
) -> wordperch_accounts::Result<vault::Status> {
    let statuses = store.read(|db| vault::statuses(db, principal, now))?;
    statuses
        .into_iter()
        .find(|s| s.kind == slot.kind && s.provider == slot.provider)
        .ok_or(Error::Internal(wordperch_domain::thrown::NO_MATCH))
}

/// `relinkKavita`: the key must belong to the Kavita account the reader signed in with. One Kavita refuses is
/// `invalid_credential`; any other failure reaching Kavita answers as the library's.
async fn relink_kavita(api: &Arc<Api>, parts: &Parts, key: zeroize::Zeroizing<String>) -> Result<vault::Status, Stop> {
    let token = token(api, parts, false).await?;
    let (grant, linked, connection, base) = api
        .db(move |store| {
            let grant = accounts::signed_in(store, token.as_deref(), false, now())?;
            store.read(|db| {
                let connection = accounts::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                let linked = upstream::of_grant(db, &grant)?;
                let base: Option<String> = rusqlite::OptionalExtension::optional(db.query_row(
                    "SELECT base_url FROM library_connection WHERE id=?",
                    [&connection],
                    |r| r.get(0),
                ))?;
                Ok((grant, linked, connection, base))
            })
        })
        .await?;
    // No client for the library (its CA bundle) is Kotlin's 503 `reader_unavailable`, as elsewhere (C10).
    let client = base
        .and_then(|b| api.kavita(&b))
        .ok_or_else(crate::api::served::unavailable)?;
    let account = match client.account(&key).await {
        Ok(account) => account,
        Err(wordperch_kavita::Failure("upstream_key_rejected")) => {
            return Err(Stop::Fail(Error::Failure("invalid_credential")));
        }
        Err(refused) => return Err(Stop::Reply(library_failure(refused.0))),
    };
    let account = kavita::Account {
        id: &account.id,
        name: &account.name,
        created: &account.created,
    };
    if !kavita::same_account(&linked, &account) {
        return Err(Stop::Fail(Error::Failure("upstream_identity_changed")));
    }
    let aead = api.aead().ok_or(Stop::Fail(Error::Failure("reader_unavailable")))?;
    Ok(api
        .db(move |store| {
            let now = now();
            store.write(|tx| kavita::relink(tx, &aead, &grant, &connection, &key, now))?;
            status_of(store, &grant.id, vault::KAVITA, now)
        })
        .await?)
}

/// `DELETE /me/credentials/{handle}`: one of the reader's own; a handle that isn't theirs is not found.
pub(super) async fn unlink(api: &Arc<Api>, parts: &Parts, handle: String) -> Answer {
    let answer = async {
        if !trusted(api, parts) {
            return Err(untrusted());
        }
        let principal = principal(api, parts, false).await?;
        early(id_in(&handle, 1..=64, "credential_not_found"))?;
        let (p, h) = (principal.clone(), handle.clone());
        let slot = api.db(move |store| store.read(|db| vault::slot_of(db, &p, &h))).await?;
        let is_kavita =
            slot.is_some_and(|(kind, provider)| kind == vault::KAVITA.kind && provider == vault::KAVITA.provider);
        api.db(move |store| {
            store.write(|tx| {
                if is_kavita {
                    kavita::unlink(tx, &principal, &handle, now())
                } else {
                    vault::remove(tx, &principal, &handle, now())
                }
            })
        })
        .await?;
        Ok(no_content())
    };
    (Private::After, answer.await)
}

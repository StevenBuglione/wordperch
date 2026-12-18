//! A reader's own secrets (Kotlin `vault/VaultRoutes.kt`): list, link or replace, and remove. Answers carry a handle
//! and a state, never a value, and nothing here logs a secret. The Kavita key is checked with Kavita before it is
//! linked, and removing it signs the reader out everywhere: both stay Kotlin's.

use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, now, reader as accounts, vault};
use wordperch_domain::kotlin;

use crate::api::Api;
use crate::api::account::{Call, Private, Stop, early, id_in, no_content, ok, token, trusted, untrusted};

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
        if slot == vault::KAVITA {
            return Err(Stop::Forward);
        }
        let input: Input = super::object(call, MAX_BODY, &[]).await?;
        let (secret, label) = (zeroize::Zeroizing::new(input.secret), input.label);
        if kotlin::utf16_len(kotlin::trim(&secret)) < MIN_SECRET {
            return Err(Stop::Fail(Error::Failure("invalid_credential")));
        }
        vault::checked(slot, &secret, label.as_deref())?;
        let aead = api.aead().ok_or(Stop::Fail(Error::Failure("reader_unavailable")))?;
        let status = api
            .db(move |store| {
                let now = now();
                store.write(|tx| vault::link_labelled(tx, &aead, &principal, slot, &secret, label.as_deref(), now))?;
                let statuses = store.read(|db| vault::statuses(db, &principal, now))?;
                statuses
                    .into_iter()
                    .find(|s| s.kind == slot.kind && s.provider == slot.provider)
                    .ok_or(Error::Internal(
                        "Collection contains no element matching the predicate.",
                    ))
            })
            .await?;
        Ok(ok(&status))
    };
    (Private::After, answer.await)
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
        if slot.is_some_and(|(kind, provider)| kind == vault::KAVITA.kind && provider == vault::KAVITA.provider) {
            return Err(Stop::Forward);
        }
        api.db(move |store| store.write(|tx| vault::remove(tx, &principal, &handle, now())))
            .await?;
        Ok(no_content())
    };
    (Private::After, answer.await)
}

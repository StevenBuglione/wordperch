use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_core::language::Language;
use wordperch_notify_api::automations::{
    Automations as _, HOOK, MARKDOWN, Outcome, READWISE, Record, TestResult, WEBHOOK,
};
use wordperch_notify_api::hooks::HooksCalls as _;
use wordperch_notify_api::targets::Targets as _;
use wordperch_notify_api::words;
use wordperch_store::now;

use super::{EN, guarded, hook_chosen, id, principal, privately, webhook};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Stop, ok, trusted, untrusted};
use crate::api::support::language;

pub(super) async fn test<S: Services>(api: &Arc<Api<S>>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let language = language(parts);
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let aead = api.aead();
    let (record, secret) = api
        .db(move |store| {
            store.read(|db| {
                let record = S::NotifyAutomations::own(db, &reader, &automation)?;
                let secret = match &aead {
                    Some(aead) if record.target != MARKDOWN && record.target != HOOK => {
                        S::NotifyAutomations::secret(db, aead, &record)?
                    }
                    _ => None,
                };
                Ok((record, secret))
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    let outcome = guarded(try_target(api, &record, secret, language)).await;
    Ok(ok(&TestResult {
        state: outcome.state().into(),
        detail: outcome.detail().map(|detail| words::said(detail, language)),
    }))
}

async fn try_target<S: Services>(
    api: &Arc<Api<S>>,
    record: &Record,
    secret: Option<String>,
    language: Language,
) -> Result<Outcome, Stop> {
    let options = &api.config.automation;
    match record.target.as_str() {
        HOOK => {
            let chosen = hook_chosen(api, record).await?;
            Ok(S::NotifyHooks::test(&api.plugin_host().await, chosen, record, now(), language).await?)
        }
        WEBHOOK => {
            let kind = record.events.first().map_or("book.finished", String::as_str);
            let event = S::NotifyTargets::sample(kind, now(), language)?;
            webhook::<S>(record, &event, secret, options.allow_private).await
        }
        READWISE => Ok(S::NotifyTargets::readwise_test(|| secret, &options.readwise).await),
        _ => {
            let folder = S::NotifyTargets::markdown_folder(options.export_root.as_deref(), record);
            Ok(
                tokio::task::spawn_blocking(move || S::NotifyTargets::markdown_test(folder))
                    .await
                    .unwrap_or_else(|_| Outcome::Retry(words::unsent(EN).into(), None)),
            )
        }
    }
}

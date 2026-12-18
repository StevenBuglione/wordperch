//! `GET /api/v2/providers` while the front door runs plugins (Kotlin `providerDescriptors`): the reading providers
//! plugins' assistants add, each as the reader may use it (R11, `canUseProvider`).
//!
//! A provider the reader holds the owner's grant for (and, for a registry plugin, turned on) is probed: ready when
//! the plugin says so within `RENDER_TIMEOUT`, with the two tasks plugins run. Any other is listed unready with
//! `provider_grant_required`. Kotlin also lists a local model here; while one is set (`local_model`), this route stays
//! Kotlin's, so its list then leaves out plugins' assistants.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts::reader;
use wordperch_api::types::ProviderDescriptor;
use wordperch_plugins::bindings::exports::wordperch::plugin::plugin::Destination;
use wordperch_plugins::{Caller, RENDER_TIMEOUT};
use wordperch_study::grants;

use super::Plugins;
use crate::api::Api;
use crate::api::account::{Stop, token};
use crate::api::support::{failure_after_private, private_json};

/// A plugin's assistant as a provider (`PluginReadingProvider`).
struct Assistant {
    plugin: String,
    id: String,
    model: String,
    destination: &'static str,
}

impl Assistant {
    fn id(&self) -> String {
        format!("plugin:{}:{}", self.plugin, self.id)
    }

    fn profile(&self) -> String {
        format!("plugin:{}:{}:{}", self.plugin, self.id, self.model)
    }
}

fn valid(id: &str, model: &str) -> bool {
    let id_ok = (1..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let model_ok = (1..=80).contains(&model.len())
        && model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'));
    id_ok && model_ok
}

pub(super) async fn serve(api: &Arc<Api>, plugins: &Plugins, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    let assistants: Vec<Assistant> = plugins
        .host
        .running()
        .iter()
        .flat_map(|running| {
            running
                .contributions()
                .reading_assistants
                .iter()
                .filter(|assistant| valid(&assistant.id, &assistant.model))
                .map(|assistant| Assistant {
                    plugin: running.id().to_owned(),
                    id: assistant.id.clone(),
                    model: assistant.model.clone(),
                    destination: match assistant.destination {
                        Destination::Local => "local",
                        Destination::Remote => "remote",
                    },
                })
        })
        .collect();
    let profiles: Vec<String> = assistants.iter().map(Assistant::profile).collect();
    // Made private before the reader is checked: a failure from here on carries the headers twice.
    let allowed = api
        .db(move |store| {
            let grant = reader::signed_in(store, token.as_deref(), false, wordperch_accounts::now())?;
            store.read(|db| {
                profiles
                    .iter()
                    .map(|profile| {
                        Ok((
                            grants::can_use(db, &grant.id, profile, false)?,
                            grants::can_use(db, &grant.id, profile, true)?,
                        ))
                    })
                    .collect::<wordperch_accounts::Result<Vec<_>>>()
            })
        })
        .await
        .map_err(|e| Stop::Reply(failure_after_private(&e)))?;
    let mut descriptors = Vec::with_capacity(assistants.len());
    for (assistant, (allowed, scheduled)) in assistants.iter().zip(allowed) {
        descriptors.push(if allowed {
            let ready = probe(plugins, assistant).await;
            descriptor(
                assistant,
                ready,
                true,
                scheduled,
                (!ready).then_some("provider_unavailable"),
            )
        } else {
            descriptor(assistant, false, false, false, Some("provider_grant_required"))
        });
    }
    Ok(private_json(StatusCode::OK, &descriptors))
}

/// Whether the plugin says its assistant is ready; any failure is "not ready".
async fn probe(plugins: &Plugins, assistant: &Assistant) -> bool {
    let Some(running) = plugins.host.plugin(&assistant.plugin) else {
        return false;
    };
    running
        .ready(&Caller::Plugin, &assistant.id, RENDER_TIMEOUT)
        .await
        .unwrap_or(false)
}

fn descriptor(
    assistant: &Assistant,
    ready: bool,
    granted: bool,
    can_schedule: bool,
    reason: Option<&str>,
) -> ProviderDescriptor {
    ProviderDescriptor {
        id: assistant.id(),
        kind: "plugin".into(),
        destination: assistant.destination.into(),
        model: assistant.model.clone(),
        profile: assistant.profile(),
        ready,
        tasks: if ready {
            vec!["study_prompt".into(), "chapter_summary".into()]
        } else {
            Vec::new()
        },
        version: None,
        granted: Some(granted),
        can_schedule: Some(can_schedule),
        reason: reason.map(str::to_owned),
    }
}

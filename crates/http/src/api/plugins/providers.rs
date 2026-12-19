use std::sync::Arc;
use wordperch_accounts_api::keys::Keys as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_study_api::grants::Grants as _;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::ProviderDescriptor;
use wordperch_plugins_api::host::Host as _;
use wordperch_plugins_api::library::Caller;
use wordperch_plugins_api::running::{RENDER_TIMEOUT, Running as _};
use wordperch_plugins_api::types::Destination;

use super::{Plugins, cookie_reader, reader_token};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::support::{failure_after_private, private_json};

fn after_private(stop: Stop) -> Stop {
    match stop {
        Stop::Fail(e) => Stop::Reply(failure_after_private(&e)),
        other @ (Stop::Reply(_) | Stop::Library(_)) => other,
    }
}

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

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    parts: &Parts,
) -> Result<Response, Stop> {
    let token = reader_token(api, parts).await?;
    let key = match token.as_deref() {
        Some(key) if S::AccountsKeys::token_shaped(key) => {
            Some(cookie_reader(api, token.clone()).await.map_err(after_private)?.grant.id)
        }
        _ => None,
    };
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
    let allowed = api
        .db(move |store| {
            let reader = match key {
                Some(reader) => reader,
                None => S::AccountsReader::signed_in(store, token.as_deref(), false, wordperch_store::now())?.id,
            };
            store.read(|db| {
                profiles
                    .iter()
                    .map(|profile| {
                        Ok((
                            S::StudyGrants::can_use(db, &reader, profile, false)?,
                            S::StudyGrants::can_use(db, &reader, profile, true)?,
                        ))
                    })
                    .collect::<wordperch_store::Result<Vec<_>>>()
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

async fn probe<S: Services>(plugins: &Plugins<S>, assistant: &Assistant) -> bool {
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

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::{IntoResponse as _, Response};
use wordperch_contract::types::{PluginFolder, PluginFolderChoice, PluginFolders};
use wordperch_core::language::Language;
use wordperch_plugins_api::folders::{Folder, Overview};
use wordperch_plugins_api::host::{Host as _, HostError};
use wordperch_store::Error;

use super::admin::host_failure;
use super::{Plugins, source_request};
use crate::Services;
use crate::api::account::{Call, Stop, sent_from_here};
use crate::api::support::{error, language, private_json};
use crate::api::{Api, screen};

#[derive(Debug, Clone)]
pub(in crate::api) enum Ask {
    List,
    Add,
    Remove(String),
    Look,
}

fn folder(folder: Folder) -> PluginFolder {
    PluginFolder {
        id: folder.id,
        directory: folder.directory,
        ready: folder.ready,
        waiting: folder.waiting,
        unreadable: folder.unreadable,
        looked_at: folder.looked_at,
        problem: folder.problem,
    }
}

fn shown(overview: Overview) -> PluginFolders {
    PluginFolders {
        label: overview.label,
        help: Some(overview.help).filter(|help| !help.is_empty()),
        folders: overview.folders.into_iter().map(folder).collect(),
        available: overview.available,
        reachable: overview.reachable,
    }
}

async fn asked<S: Services, T: Send + 'static>(
    plugins: &Plugins<S>,
    work: impl FnOnce(&S::PluginHost) -> Result<T, HostError<Error>> + Send + 'static,
) -> Result<T, Stop> {
    let host = plugins.host.clone();
    tokio::task::spawn_blocking(move || work(&host))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("a plugin's folders could not be read")))?
        .map_err(host_failure)
}

pub(in crate::api) async fn of<S: Services>(
    plugins: &Plugins<S>,
    id: &str,
    language: Language,
) -> Result<Option<PluginFolders>, Stop> {
    let id = id.to_owned();
    let overview = asked(plugins, move |host| host.folders(&id, language)).await?;
    Ok(overview.map(shown))
}

pub(in crate::api) async fn look_again<S: Services>(plugins: &Plugins<S>, ids: Vec<String>) -> Result<(), Stop> {
    asked(plugins, move |host| {
        for id in ids {
            if host.folders(&id, Language::default())?.is_some() {
                host.look_again(&id)?;
            }
        }
        Ok(())
    })
    .await
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    id: String,
    ask: Ask,
) -> Result<Response, Stop> {
    if !matches!(ask, Ask::List) {
        sent_from_here(api, &call.parts)?;
    }
    let plugin = id.clone();
    match ask {
        Ask::List => {}
        Ask::Add => {
            let choice: PluginFolderChoice = source_request(call, "invalid_plugin_request", 4096).await?;
            asked(plugins, move |host| host.choose_folder(&plugin, &choice.directory)).await?;
        }
        Ask::Remove(folder) => asked(plugins, move |host| host.remove_folder(&plugin, &folder)).await?,
        Ask::Look => {
            asked(plugins, move |host| host.look_again(&plugin)).await?;
            screen::soon(api);
            return Ok(StatusCode::ACCEPTED.into_response());
        }
    }
    let Some(folders) = of(plugins, &id, language(&call.parts)).await? else {
        return Err(Stop::Reply(error(StatusCode::NOT_FOUND, "plugin_not_found")));
    };
    Ok(private_json(StatusCode::OK, &folders))
}

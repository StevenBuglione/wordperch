mod adoption;
mod idle;
mod install;
mod items;
mod mending;
mod removal;
mod updates;
mod why;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use wordperch_contract::types::{MarketplaceGet, PluginUpdateKind, PluginUpdatesChange};
use wordperch_plugins_api::host::Host as _;
use wordperch_plugins_api::market::Market as _;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, finish, sent_from_here};
use super::people::agreeing::{self, Word};
use super::plugins::refusal::{refusal, said_in};
use super::plugins::registries::refused;
use super::plugins::{Plugins, source_request};
use super::support::{error, language, private, private_json, query};
use crate::Services;

pub(super) use adoption::{adopt, adopt_signed_in, connected_programs, need, providers, readers};
pub use adoption::{copies_stop_with_a_restore, parts_in_a_backup};
pub(super) use idle::{night, quiet, quiet_for};
pub(super) use install::{claim, connect};
pub(super) use updates::Updating;

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Remove(String),
    Get(String),
    Cancel(String),
    Updates,
    SetUpdates,
    UpdateAll,
    Update(PluginUpdateKind, String),
    Later(PluginUpdateKind, String),
    Back(PluginUpdateKind, String),
    NoSuchKind,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(rest) = local.strip_prefix("admin/plugin-updates") {
        return update_route(method, rest);
    }
    let rest = local.strip_prefix("admin/marketplace")?;
    if rest.is_empty() {
        return (*method == Method::GET).then_some(Route::List);
    }
    let rest = rest.strip_prefix('/')?;
    let (id, action) = rest.split_once('/').unwrap_or((rest, ""));
    let id = super::segment(id)?;
    match (method, action) {
        (&Method::DELETE, "") => Some(Route::Remove(id)),
        (&Method::POST, "get") => Some(Route::Get(id)),
        (&Method::POST, "cancel") => Some(Route::Cancel(id)),
        _ => None,
    }
}

fn update_route(method: &Method, rest: &str) -> Option<Route> {
    if rest.is_empty() {
        return match *method {
            Method::GET => Some(Route::Updates),
            Method::PUT => Some(Route::SetUpdates),
            Method::POST => Some(Route::UpdateAll),
            _ => None,
        };
    }
    let mut parts = rest.strip_prefix('/')?.split('/');
    let kind = match parts.next()? {
        "plugin" => Some(PluginUpdateKind::Plugin),
        "program" => Some(PluginUpdateKind::Program),
        _ => None,
    };
    let id = super::segment(parts.next()?)?;
    let action = parts.next()?;
    if *method != Method::POST || parts.next().is_some() {
        return None;
    }
    let to: fn(PluginUpdateKind, String) -> Route = match action {
        "update" => Route::Update,
        "later" => Route::Later,
        "back" => Route::Back,
        _ => return None,
    };
    Some(kind.map_or(Route::NoSuchKind, |kind| to(kind, id)))
}

pub(super) fn start<S: Services>(api: &Arc<Api<S>>) {
    install::resume(api);
    idle::spawn(api);
    mending::spawn(api);
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let language = language(&call.parts);
    let result = dispatch(api, &mut call, route).await;
    Ok(finish(Private::After, said_in(result, language)))
}

async fn dispatch<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    allowed(api, &call.parts, &route)?;
    let Some(plugins) = api.running_plugins().await else {
        return Err(problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "plugins_unavailable",
            "Plugins can't run on this server right now.",
        ));
    };
    match route {
        Route::List | Route::Remove(_) | Route::Get(_) | Route::Cancel(_) => shop(api, &plugins, call, route).await,
        Route::Updates
        | Route::SetUpdates
        | Route::UpdateAll
        | Route::Update(..)
        | Route::Later(..)
        | Route::Back(..)
        | Route::NoSuchKind => update(api, &plugins, call, route).await,
    }
}

fn allowed<S: Services>(api: &Arc<Api<S>>, parts: &Parts, route: &Route) -> Result<(), Stop> {
    match route {
        Route::List | Route::Updates => Ok(()),
        Route::Remove(_)
        | Route::Get(_)
        | Route::Cancel(_)
        | Route::SetUpdates
        | Route::UpdateAll
        | Route::Update(..)
        | Route::Later(..)
        | Route::Back(..)
        | Route::NoSuchKind => sent_from_here(api, parts),
    }
}

async fn shop<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    route: Route,
) -> Result<Response, Stop> {
    let (ok, language) = (StatusCode::OK, language(&call.parts));
    Ok(match route {
        Route::List => private_json(ok, &items::list(api, plugins, language).await?),
        Route::Get(id) => {
            let wanted: MarketplaceGet = source_request(call, "invalid_plugin_request", 16_384).await?;
            let reader = super::ai_accounts::reader(api, &call.parts, false).await.ok();
            let fresh = !plugins.host.list().is_ok_and(|all| all.iter().any(|one| one.id == id));
            let item = install::get(api, plugins, &id, &wanted, reader, language).await?;
            if fresh || wanted.allow {
                Box::pin(agreeing::choose(api, &id, Word::AllItAsks)).await?;
            }
            private_json(StatusCode::ACCEPTED, &item)
        }
        Route::Cancel(id) => private_json(ok, &install::cancel(api, plugins, &id, language).await?),
        Route::Remove(id) => {
            let sign_ins = query(&call.parts.uri, "signIns");
            removal::remove(api, plugins, &id, sign_ins.as_deref()).await?;
            let mut reply = StatusCode::NO_CONTENT.into_response();
            private(reply.headers_mut());
            reply
        }
        Route::Updates
        | Route::SetUpdates
        | Route::UpdateAll
        | Route::Update(..)
        | Route::Later(..)
        | Route::Back(..)
        | Route::NoSuchKind => return Err(not_found()),
    })
}

async fn update<S: Services>(
    api: &Arc<Api<S>>,
    plugins: &Plugins<S>,
    call: &mut Call,
    route: Route,
) -> Result<Response, Stop> {
    let (ok, language) = (StatusCode::OK, language(&call.parts));
    Ok(match route {
        Route::SetUpdates => {
            let change: PluginUpdatesChange = source_request(call, "invalid_plugin_request", 256).await?;
            plugins.market.set_automatic(change.automatic).map_err(refused)?;
            private_json(ok, &updates::list(api, plugins, language).await?)
        }
        Route::Updates => private_json(ok, &updates::list(api, plugins, language).await?),
        Route::UpdateAll => private_json(StatusCode::ACCEPTED, &updates::all(api, plugins, language).await?),
        Route::Update(kind, id) => {
            let wanted: MarketplaceGet = source_request(call, "invalid_plugin_request", 16_384).await?;
            updates::one(api, plugins, kind, &id, &wanted).await?;
            if wanted.allow && kind == PluginUpdateKind::Plugin {
                Box::pin(agreeing::choose(api, &id, Word::AllItAsks)).await?;
            }
            private_json(StatusCode::ACCEPTED, &updates::list(api, plugins, language).await?)
        }
        Route::Later(kind, id) => {
            let later: wordperch_contract::types::PluginUpdateLater =
                source_request(call, "invalid_plugin_request", 1024).await?;
            updates::later(api, plugins, kind, &id, &later.version).await?;
            private_json(ok, &updates::list(api, plugins, language).await?)
        }
        Route::Back(kind, id) => {
            updates::back(api, plugins, kind, &id).await?;
            private_json(ok, &updates::list(api, plugins, language).await?)
        }
        Route::NoSuchKind | Route::List | Route::Remove(_) | Route::Get(_) | Route::Cancel(_) => {
            return Err(not_found());
        }
    })
}

fn problem(status: StatusCode, code: &str, detail: &str) -> Stop {
    Stop::Reply(refusal(status, code, detail))
}

fn conflict(code: &str, detail: &str) -> Stop {
    problem(StatusCode::CONFLICT, code, detail)
}

fn not_found() -> Stop {
    Stop::Reply(error(StatusCode::NOT_FOUND, "item_not_found"))
}

fn engine_failure(failure: &wordperch_agents::Error) -> Stop {
    tracing::warn!(problem = failure.message(), "an AI program could not be changed");
    Stop::Fail(Error::Internal("the AI sandbox could not finish the change"))
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed and read the database directly")]
pub(super) mod tests;

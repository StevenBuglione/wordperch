#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod asked;
mod night;
mod published;
#[cfg(test)]
mod told;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_contract::types as t;
use wordperch_jobs_api::alerts::{Alerts as _, KnownRelease};
use wordperch_store::now;
use wordperch_updates_api::{Change, Kind, Phase, Refusal, Updates as _, View};

use super::account::{Call, Private, Stop, finish, ok, sent_from_here};
use super::support::{error, json};
use super::{Api, Upkeep};
use crate::Services;

const LARGEST: usize = 1024;
const LOOKED_LATELY: i64 = 10 * 60;

#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Show,
    Start,
    Back,
    Automatic,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local.strip_prefix("admin/server-update")?) {
        (&Method::GET, "") => Some(Route::Show),
        (&Method::POST, "") => Some(Route::Start),
        (&Method::POST, "/back") => Some(Route::Back),
        (&Method::PUT, "/automatic") => Some(Route::Automatic),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Show => show(api).await,
        Route::Start | Route::Back => begin(api, &mut call, route).await,
        Route::Automatic => choose(api, &mut call).await,
    };
    Ok(finish(Private::After, result))
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    published::spawn(api);
    night::spawn(api);
}

async fn asked<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    work: impl FnOnce(&S::Updates) -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    let updates = api.updates.clone();
    tokio::task::spawn_blocking(move || work(&updates))
        .await
        .unwrap_or(Err(Refusal::NotKept))
}

async fn look<S: Services>(api: &Arc<Api<S>>) {
    if let Err(refusal) = asked(api, S::Updates::look).await {
        tracing::warn!(?refusal, "the server could not ask for the newest version");
    }
}

async fn viewed<S: Services>(api: &Arc<Api<S>>) -> View {
    asked(api, |updates| Ok(updates.view())).await.unwrap_or_default()
}

async fn answer<S: Services>(api: &Arc<Api<S>>, view: View) -> Result<t::ServerUpdate, Stop> {
    let known = api.db(|store| store.read(|db| Ok(S::Jobs::release(db)?))).await?;
    Ok(shown(&api.config.upkeep, known, view))
}

async fn show<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    let view = viewed(api).await;
    let old = view.state.looked_at.is_none_or(|at| now() - at > LOOKED_LATELY);
    if view.by_itself() && old && !view.changing() {
        look(api).await;
    }
    Ok(ok(&answer(api, view).await?))
}

async fn begin<S: Services>(api: &Arc<Api<S>>, call: &mut Call, route: Route) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let choice: t::ServerVersionChoice = call.json(LARGEST, "invalid_version_choice").await?;
    if api.backups.restoring().is_some() {
        return Err(refused(Refusal::Busy));
    }
    let back = matches!(route, Route::Back);
    let view = asked(api, move |updates| {
        if back {
            updates.go_back(&choice.version)
        } else if updates.view().by_itself() {
            updates.update(&choice.version, false)
        } else {
            Err(Refusal::Unavailable)
        }
    })
    .await
    .map_err(refused)?;
    Ok(json(StatusCode::ACCEPTED, &answer(api, view).await?))
}

async fn choose<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let choice: t::AutomaticUpdates = call.json(LARGEST, "invalid_updates_choice").await?;
    let view = asked(api, move |updates| {
        if updates.view().by_itself() {
            updates.choose(choice.on)
        } else {
            Err(Refusal::Unavailable)
        }
    })
    .await
    .map_err(refused)?;
    api.alerts.look();
    Ok(ok(&answer(api, view).await?))
}

const fn answered(refusal: Refusal) -> (StatusCode, &'static str) {
    match refusal {
        Refusal::Unavailable => (StatusCode::CONFLICT, "updates_elsewhere"),
        Refusal::VersionChanged => (StatusCode::CONFLICT, "version_changed"),
        Refusal::Busy => (StatusCode::CONFLICT, "busy"),
        Refusal::NotKept => (StatusCode::SERVICE_UNAVAILABLE, "manager_unavailable"),
    }
}

fn refused(refusal: Refusal) -> Stop {
    let (status, code) = answered(refusal);
    Stop::Reply(error(status, code))
}

pub(super) fn worth_telling(upkeep: &Upkeep, known: Option<&KnownRelease>, view: &View) -> Option<String> {
    if !view.by_itself() {
        return published::newer_release(upkeep, known);
    }
    let offer = view.state.offer.as_ref()?;
    (!view.automatic && !offer.failed).then(|| offer.version.clone())
}

fn shown(upkeep: &Upkeep, known: Option<KnownRelease>, view: View) -> t::ServerUpdate {
    let (by_itself, automatic, state) = (view.by_itself(), view.automatic, view.state);
    let back = state.back.map(|back| t::ServerBack {
        version: back.version,
        since: back.since,
        keeps_writing: back.keeps_writing,
    });
    let change = state.change.map(changed);
    if by_itself {
        let newer = state.offer.is_some();
        let set_aside = state.offer.as_ref().map(|offer| offer.failed);
        let (latest, whats_new) = match state.offer {
            Some(offer) => (offer.version, offer.whats_new),
            None => (upkeep.version.clone(), state.whats_new),
        };
        return t::ServerUpdate {
            current: upkeep.version.clone(),
            latest: Some(latest),
            newer,
            notes: None,
            checks: true,
            checked_at: state.looked_at,
            install: t::ServerInstall::Managed,
            whats_new,
            automatic: Some(automatic),
            set_aside,
            back,
            change,
        };
    }
    let newer = published::newer_release(upkeep, known.as_ref()).is_some();
    let known = known.filter(|_| upkeep.releases.is_some());
    t::ServerUpdate {
        current: upkeep.version.clone(),
        newer,
        checks: upkeep.releases.is_some(),
        checked_at: known.as_ref().map(|known| known.checked_at),
        notes: known.as_ref().and_then(|known| known.notes.clone()),
        latest: known.and_then(|known| known.version),
        install: upkeep.install,
        whats_new: if newer { Vec::new() } else { state.whats_new },
        automatic: None,
        set_aside: None,
        back,
        change,
    }
}

fn changed(change: Change) -> t::ServerChange {
    t::ServerChange {
        kind: match change.kind {
            Kind::Update => t::ServerChangeKind::Update,
            Kind::Back => t::ServerChangeKind::Back,
        },
        version: change.version,
        state: match change.phase {
            Phase::Asked => t::ServerChangeState::Asked,
            Phase::Preparing => t::ServerChangeState::Preparing,
            Phase::Trying => t::ServerChangeState::Trying,
            Phase::BackingUp => t::ServerChangeState::BackingUp,
            Phase::Restarting => t::ServerChangeState::Restarting,
            Phase::Checking => t::ServerChangeState::Checking,
            Phase::Done => t::ServerChangeState::Done,
            Phase::WentBack => t::ServerChangeState::WentBack,
            Phase::Refused => t::ServerChangeState::Refused,
        },
        percent: i64::from(change.percent),
        automatic: change.automatic,
        at: change.at,
        problem: change.problem.map(|fault| t::ServerFault {
            code: fault.code,
            cause: fault.cause,
            needs_person: fault.needs_person,
        }),
        returned: i64::try_from(change.returned).ok().filter(|count| *count > 0),
    }
}

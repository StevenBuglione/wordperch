mod admin;
mod diary;
mod home;
mod library;
mod pages;
mod shelving;
mod talk;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;
mod timer;
mod told;
mod unread;
mod writing;

pub(super) use home::{Shows, on_home, shows};
pub(super) use pages::allowed;
pub(super) use talk::{Asking, Told, WORDS_AT_ONCE, by_an_agent, may_be_asked};
#[cfg(test)]
pub(super) use timer::round;
pub(super) use timer::spawn;

use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_creations_api::run::Language;
use wordperch_library_api::catalog::query::View;

use super::account::{Call, Private, Stop, finish, token};
use super::browse::{DEFAULT_WPM, view};
use super::catalog::{Reader, reader};
use super::support::query as param;
use super::{Api, segment};
use crate::Services;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Route {
    List,
    Keep,
    Preview,
    Clock,
    CloseOffer,
    One(String),
    Change(String),
    Remove(String),
    History(String),
    Press { display: bool, helper: String },
    Undo { helper: String, run: String },
    Admin,
    Turn,
}

fn pressed(display: bool, local: &str) -> Option<Route> {
    let helper = local.strip_prefix("me/helpers/")?.strip_suffix("/press")?;
    segment(helper).map(|helper| Route::Press { display, helper })
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if let Some(shown) = local.strip_prefix("display/") {
        return (*method == Method::POST).then(|| pressed(true, shown))?;
    }
    let fixed = match (method, local) {
        (&Method::GET, "me/helpers") => Some(Route::List),
        (&Method::POST, "me/helpers") => Some(Route::Keep),
        (&Method::POST, "me/helpers/preview") => Some(Route::Preview),
        (&Method::PUT, "me/helpers/clock") => Some(Route::Clock),
        (&Method::DELETE, "me/helpers/offer") => Some(Route::CloseOffer),
        (&Method::GET, "admin/helpers") => Some(Route::Admin),
        (&Method::PUT, "admin/helpers") => Some(Route::Turn),
        _ => None,
    };
    if fixed.is_some() || matches!(local, "me/helpers/preview" | "me/helpers/clock" | "me/helpers/offer") {
        return fixed;
    }
    let rest = local.strip_prefix("me/helpers/")?;
    let Some((helper, action)) = rest.split_once('/') else {
        let helper = segment(rest)?;
        return match *method {
            Method::GET => Some(Route::One(helper)),
            Method::PATCH => Some(Route::Change(helper)),
            Method::DELETE => Some(Route::Remove(helper)),
            _ => None,
        };
    };
    match (method, action) {
        (&Method::GET, "history") => segment(helper).map(Route::History),
        (&Method::POST, "press") => pressed(false, local),
        (&Method::POST, _) => {
            let run = segment(action.strip_prefix("runs/")?.strip_suffix("/undo")?)?;
            segment(helper).map(|helper| Route::Undo { helper, run })
        }
        _ => None,
    }
}

struct Opened {
    reader: Reader,
    view: View,
    language: Language,
    pace: i64,
    asked_pace: Option<i64>,
}

fn asking(parts: &Parts) -> (Language, Option<i64>) {
    let language = match param(&parts.uri, "language").as_deref() {
        Some("es") => Language::Spanish,
        Some(_) | None => Language::English,
    };
    let pace = param(&parts.uri, "wpm").and_then(|pace| pace.parse().ok());
    (language, pace.filter(|pace| (60..=2_400).contains(pace)))
}

async fn opened<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Opened, Stop> {
    let (language, asked_pace) = asking(parts);
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    let (_, view, _) = view(api, &reader).await?;
    Ok(Opened {
        reader,
        view,
        language,
        pace: asked_pace.unwrap_or(DEFAULT_WPM),
        asked_pace,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::List => pages::list(api, &call.parts).await,
        Route::Preview => pages::preview(api, &mut call).await,
        Route::One(id) => pages::page(api, &call.parts, id).await,
        Route::History(id) => pages::history(api, &call.parts, id).await,
        Route::Keep => writing::keep(api, &mut call).await,
        Route::Change(id) => writing::change(api, &mut call, id).await,
        Route::Remove(id) => writing::remove(api, &call.parts, id).await,
        Route::Clock => writing::clock(api, &mut call).await,
        Route::CloseOffer => writing::close_offer(api, &call.parts).await,
        Route::Press { display, helper } => writing::press(api, &mut call, display, helper).await,
        Route::Undo { helper, run } => writing::undo(api, &call.parts, helper, run).await,
        Route::Admin => admin::show(api).await,
        Route::Turn => admin::turn(api, &mut call).await,
    };
    Ok(finish(Private::Before, result))
}

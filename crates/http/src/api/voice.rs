mod socket;

use crate::hosts::Talk;
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::providers::accounts::Accounts as _;
use wordperch_intelligence_api::providers::codex::CodexProvider as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_intelligence_api::voice::VoiceCalls as _;
use wordperch_intelligence_api::voice::session::SessionCalls as _;

use axum::extract::FromRequestParts as _;
use axum::extract::Request;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use socket::Socket;
use wordperch_intelligence_api::providers::AccountStatus;
use wordperch_intelligence_api::voice;
use wordperch_intelligence_api::voice::Opening;
use wordperch_intelligence_api::voice::session::Incoming;
use wordperch_intelligence_api::voice::session::Outgoing;

use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, trusted};
use super::support::{cookie, error};
use crate::Ports;
use crate::Services;

const READER_COOKIE: &str = "wordperch-reader";
const OPENING: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub(super) enum Route {
    Availability,
    Live,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/voice") => Some(Route::Availability),
        (&Method::GET, "me/voice/live") => Some(Route::Live),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    match route {
        Route::Availability => {
            let result = availability(api, &call.parts).await;
            Ok(finish(Private::After, result))
        }
        Route::Live => Ok(live(api, call).await),
    }
}

async fn availability<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if cookie(&parts.headers, READER_COOKIE).is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    let reader = super::ai_accounts::reader(api, parts, false).await?;
    let accounts = super::ai_accounts::accounts(api).await?;
    let refusal = match accounts.voice() {
        None => Some(("codex_voice_unavailable", voice::OFF)),
        Some(provider) => {
            let who = reader.clone();
            match api
                .db(move |store| store.read(|db| S::AiVoice::refusal(db, &who)))
                .await?
            {
                Some(refusal) => Some(refusal),
                None => (provider.status(&reader).await.ok() != Some(AccountStatus::Connected))
                    .then_some(("signed_out", voice::SIGNED_OUT)),
            }
        }
    };
    Ok(ok(&json!({
        "available": refusal.is_none(),
        "account": voice::ACCOUNT,
        "reason": refusal.map(|r| r.1),
        "code": refusal.map(|r| r.0),
    })))
}

struct Connection {
    trusted: bool,
    token: Option<String>,
    served: bool,
}

async fn live<S: Services>(api: &Arc<Api<S>>, mut call: Call) -> Response {
    let token = cookie(&call.parts.headers, READER_COOKIE).map(str::to_owned);
    let served = api.serves_library().await;
    let upgrade = match WebSocketUpgrade::from_request_parts(&mut call.parts, &()).await {
        Ok(upgrade) => upgrade,
        Err(refused) => return refused.into_response(),
    };
    let connection = Connection {
        trusted: trusted(api, &call.parts),
        token,
        served,
    };
    let api = Arc::clone(api);
    socket::limited(upgrade).on_upgrade(move |ws| {
        socket::run(ws, socket::Timing::default(), move |mut socket| async move {
            session(&api, connection, &mut socket).await;
        })
    })
}

async fn session<S: Services>(api: &Arc<Api<S>>, connection: Connection, socket: &mut Socket) {
    if !connection.trusted {
        drop(
            socket
                .outgoing
                .send(Outgoing::Close(voice::session::POLICY, "untrusted_origin".into()))
                .await,
        );
        return;
    }
    let Some((token, reader, provider)) = admitted(api, &connection, socket).await else {
        return;
    };
    let first = match tokio::time::timeout(OPENING, socket.incoming.recv()).await {
        Ok(None) => return,
        Ok(Some(frame)) => Some(frame),
        Err(_) => None,
    };
    let text = match &first {
        Some(Incoming::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let open = match voice::opening(text) {
        Opening::Open(open) => open,
        Opening::Denied(code, words) => return S::AiVoiceSession::deny(socket, code, words).await,
        Opening::Dropped => return,
    };
    let (title, passage) = match fence(api, token, &open).await {
        Ok(found) => found,
        Err(Fence::Denied(code)) => {
            return S::AiVoiceSession::deny(socket, code, voice::passage_words(code)).await;
        }
        Err(Fence::Thrown) => return,
    };
    let talk = Talk::<S> {
        tasks: match api.threads() {
            Ok(threads) => Arc::clone(threads.tasks()),
            Err(_) => return,
        },
        provider,
        reader,
        book: open.book,
        title,
        passage,
        spoken: open.spoken,
        limits: voice::session::Limits::default(),
    };
    S::AiVoiceSession::talk::<Ports<S>>(talk, socket).await;
}

async fn admitted<S: Services>(
    api: &Arc<Api<S>>,
    connection: &Connection,
    socket: &Socket,
) -> Option<(String, String, crate::hosts::CodexProvider<S>)> {
    let provider = match &connection.token {
        Some(_) if connection.served => super::ai_accounts::accounts(api)
            .await
            .ok()
            .and_then(|accounts| accounts.voice().cloned()),
        _ => None,
    };
    let (Some(token), Some(provider)) = (connection.token.clone(), provider) else {
        S::AiVoiceSession::deny(socket, "sign_in_required", voice::SIGNED_OUT).await;
        return None;
    };
    let held = token.clone();
    let Ok(grant) = api
        .db(move |store| S::AccountsReader::signed_in(store, Some(&held), false, now()))
        .await
    else {
        S::AiVoiceSession::deny(socket, "sign_in_required", voice::SIGNED_OUT).await;
        return None;
    };
    let reader = grant.id;
    let who = reader.clone();
    match api
        .db(move |store| store.read(|db| S::AiVoice::refusal(db, &who)))
        .await
    {
        Ok(None) => Some((token, reader, provider)),
        Ok(Some((code, words))) => {
            S::AiVoiceSession::deny(socket, code, words).await;
            None
        }
        Err(_) => {
            drop(
                socket
                    .outgoing
                    .send(Outgoing::Close(voice::session::INTERNAL, String::new()))
                    .await,
            );
            None
        }
    }
}

enum Fence {
    Denied(&'static str),
    Thrown,
}

async fn fence<S: Services>(api: &Arc<Api<S>>, token: String, open: &voice::Open) -> Result<(String, String), Fence> {
    let thrown = |stop: Stop| match stop {
        Stop::Fail(Error::Failure(code)) => Fence::Denied(code),
        Stop::Fail(_) | Stop::Reply(_) | Stop::Library(_) => Fence::Thrown,
    };
    let reader = super::catalog::reader(api, Some(token), false).await.map_err(thrown)?;
    if !voice::place_valid(&open.href, open.offset) {
        return Err(Fence::Denied("invalid_question"));
    }
    let title = super::book::series_name(api, &reader, &open.book)
        .await
        .map_err(thrown)?;
    let (id, book, href, offset) = (
        reader.grant.id.clone(),
        open.book.clone(),
        open.href.clone(),
        open.offset,
    );
    let passage = api
        .db(move |store| store.read(|db| S::AiVoice::passage::<Ports<S>>(db, &id, &book, &href, offset)))
        .await
        .map_err(|e| thrown(Stop::Fail(e)))?;
    Ok((wordperch_core::utf16::take(&title, 200).into_owned(), passage))
}

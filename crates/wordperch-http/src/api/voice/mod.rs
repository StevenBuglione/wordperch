//! Talk on a reader's own device (#170, M8 slice 8, Kotlin `providers/VoiceRoutes.kt`): `GET /api/v2/me/voice` says
//! whether this reader may talk and why not, and `/api/v2/me/voice/live` is the session itself, a WebSocket from a
//! trusted origin, with the operator's ChatGPT voice through Codex App Server in the sandbox.
//!
//! Rust takes both while it runs Intelligence (`WORDPERCH_RUST_INTELLIGENCE`, on by default since S9, and no local
//! model); otherwise the front door passes the upgrade to Kotlin as before. Every session Rust takes it answers
//! itself (S9): a lent book opens through the lender's access, and a case Kotlin's handler threw on (an `offset` that
//! is an object or a list, the library failing, a passage outside its text) drops the connection without a close,
//! as Kotlin's did. None is opened again on Kotlin, which runs no voice session under `intelligence-runs`.

mod socket;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::FromRequestParts as _;
use axum::extract::Request;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde_json::json;
use wordperch_accounts::{Error, now, reader as accounts};
use wordperch_intelligence::providers::AccountProvider as _;
use wordperch_intelligence::providers::AccountStatus;
use wordperch_intelligence::voice::{self, Incoming, Opening, Outgoing, Socket, Talk, deny};

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, trusted};
use super::support::{cookie, error};

const READER_COOKIE: &str = "wordperch-reader";
/// How long the device has to send its first frame.
const OPENING: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub(super) enum Route {
    Availability,
    Live,
}

/// `local` is the path after `/api/v2/`.
pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/voice") => Some(Route::Availability),
        (&Method::GET, "me/voice/live") => Some(Route::Live),
        _ => None,
    }
}

/// Answers a voice route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    if api.config.local_model {
        return Err(request);
    }
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    match route {
        Route::Availability => {
            let result = availability(api, &call.parts).await;
            finish(call, Private::After, result)
        }
        Route::Live => live(api, call).await,
    }
}

/// Whether the reader may talk now, and if not the code and the words why. A paired TV never may.
async fn availability(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    if cookie(&parts.headers, READER_COOKIE).is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    let reader = super::ai_accounts::reader(api, parts, false).await?;
    let accounts = super::ai_accounts::accounts(api).await?;
    let refusal = match accounts.voice() {
        None => Some(("codex_voice_unavailable", voice::OFF)),
        Some(provider) => {
            let who = reader.clone();
            match api.db(move |store| store.read(|db| voice::refusal(db, &who))).await? {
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

/// What the session knows from the upgrade request.
struct Connection {
    trusted: bool,
    token: Option<String>,
    served: bool,
}

/// The upgrade, once the cases Kotlin answers went to it: an API key in the reader's cookie, a library Kotlin could
/// not be asked about, and a request that isn't a WebSocket upgrade Rust can make.
async fn live(api: &Arc<Api>, mut call: Call) -> Result<Response, Request> {
    let token = cookie(&call.parts.headers, READER_COOKIE).map(str::to_owned);
    if token
        .as_deref()
        .is_some_and(|t| t.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX))
    {
        return Err(call.back());
    }
    let Some(served) = api.library_served().await else {
        return Err(call.back());
    };
    let Ok(upgrade) = WebSocketUpgrade::from_request_parts(&mut call.parts, &()).await else {
        return Err(call.back());
    };
    let connection = Connection {
        trusted: trusted(api, &call.parts),
        token,
        served,
    };
    let api = Arc::clone(api);
    Ok(socket::limited(upgrade).on_upgrade(move |ws| {
        socket::run(ws, socket::Timing::default(), move |mut socket| async move {
            session(&api, connection, &mut socket).await;
        })
    }))
}

/// The session, from its checks to its end (`webSocket("/api/v2/me/voice/live")`).
async fn session(api: &Arc<Api>, connection: Connection, socket: &mut Socket) {
    // A page on another site could open this with the reader's cookie, as browsers don't apply CORS to it: such a
    // connection closes before anything is read or sent.
    if !connection.trusted {
        let _ = socket
            .outgoing
            .send(Outgoing::Close(voice::session::POLICY, "untrusted_origin".into()))
            .await;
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
        Opening::Denied(code, words) => return deny(socket, code, words).await,
        // Kotlin's handler threw: the connection goes without a close.
        Opening::Kotlin => return,
    };
    let (title, passage) = match fence(api, token, &open).await {
        Ok(found) => found,
        Err(Fence::Denied(code)) => return deny(socket, code, voice::passage_words(code)).await,
        Err(Fence::Thrown) => return,
    };
    let talk = Talk {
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
    voice::talk(talk, socket).await;
}

/// The reader, signed in and allowed to talk; otherwise the session was refused.
async fn admitted(
    api: &Arc<Api>,
    connection: &Connection,
    socket: &Socket,
) -> Option<(String, String, wordperch_intelligence::providers::codex::CodexProvider)> {
    let provider = match &connection.token {
        Some(_) if connection.served => super::ai_accounts::accounts(api)
            .await
            .ok()
            .and_then(|accounts| accounts.voice().cloned()),
        _ => None,
    };
    let (Some(token), Some(provider)) = (connection.token.clone(), provider) else {
        deny(socket, "sign_in_required", voice::SIGNED_OUT).await;
        return None;
    };
    let held = token.clone();
    let Ok(grant) = api
        .db(move |store| accounts::signed_in(store, Some(&held), false, now()))
        .await
    else {
        deny(socket, "sign_in_required", voice::SIGNED_OUT).await;
        return None;
    };
    let reader = grant.id;
    let who = reader.clone();
    match api.db(move |store| store.read(|db| voice::refusal(db, &who))).await {
        Ok(None) => Some((token, reader, provider)),
        Ok(Some((code, words))) => {
            deny(socket, code, words).await;
            None
        }
        Err(_) => {
            let _ = socket
                .outgoing
                .send(Outgoing::Close(voice::session::INTERNAL, String::new()))
                .await;
            None
        }
    }
}

/// Why the fence turned a passage away.
enum Fence {
    /// Kotlin's `ReaderFailure`, which the session is denied with.
    Denied(&'static str),
    /// What Kotlin's `voicePassage` threw other than a `ReaderFailure` (the library failing, the server's own
    /// failure): its handler ended without a close.
    Thrown,
}

/// `voicePassage`: the book's title and the passage, from the server's own copy, within what the reader has read.
async fn fence(api: &Arc<Api>, token: String, open: &voice::Open) -> Result<(String, String), Fence> {
    let thrown = |stop: Stop| match stop {
        Stop::Fail(Error::Failure(code)) if code != wordperch_intelligence::assistant::KOTLIN_ANSWERS => {
            Fence::Denied(code)
        }
        _ => Fence::Thrown,
    };
    let reader = super::catalog::reader(api, Some(token), false).await.map_err(thrown)?;
    if !voice::place_valid(&open.href, open.offset) {
        return Err(Fence::Denied("invalid_question"));
    }
    let title = super::book::talk_series_name(api, &reader, &open.book)
        .await
        .map_err(thrown)?;
    let (id, book, href, offset) = (
        reader.grant.id.clone(),
        open.book.clone(),
        open.href.clone(),
        open.offset,
    );
    let passage = api
        .db(move |store| store.read(|db| voice::passage(db, &id, &book, &href, offset)))
        .await
        .map_err(|e| thrown(Stop::Fail(e)))?;
    Ok((wordperch_domain::kotlin::take(&title, 200).into_owned(), passage))
}

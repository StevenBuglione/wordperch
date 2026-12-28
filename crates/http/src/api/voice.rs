mod actions;
mod agents;
pub(super) mod chat;
pub(super) mod helper;
mod owner;
pub(super) mod private;
mod ready;
mod sample;
mod socket;

use crate::hosts::Talk;
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::returning::{ReturningCalls as _, Whose};
use wordperch_intelligence_api::rules::brief::{Near, brief};
use wordperch_intelligence_api::rules::catch_up::{Since, catch_up};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_intelligence_api::voice::VoiceCalls as _;
use wordperch_intelligence_api::voice::purpose::{self, Purpose, Recap};
use wordperch_intelligence_api::voice::session::SessionCalls as _;

use agents::{Found, Picked};
use axum::extract::FromRequestParts as _;
use axum::extract::Request;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use socket::Socket;
use wordperch_intelligence_api::voice;
use wordperch_intelligence_api::voice::Opening;
use wordperch_intelligence_api::voice::session::Ahead;
use wordperch_intelligence_api::voice::session::Incoming;
use wordperch_intelligence_api::voice::session::Outgoing;

use wordperch_store::{Error, now};
use wordperch_voice_api::VoiceAgent;

use super::account::{Call, Private, Stop, finish, ok, trusted};
use super::support::{cookie, failure, language, query};
use super::{Api, access};
use crate::Ports;
use crate::Services;
use crate::api::access::Token;

pub(super) use agents::Held;

const READER_COOKIE: &str = "wordperch-reader";
const OPENING: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub(super) enum Route {
    Availability,
    Live,
    Agents,
    Ready,
    Change(String),
    Sample(String),
    Receipt(String),
    Undo(String),
    Service,
    Connect,
    Disconnect,
    First,
    Owner(String),
    Test,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local) {
        (&Method::GET, "me/voice") => Some(Route::Availability),
        (&Method::GET, "me/voice/live") => Some(Route::Live),
        (&Method::GET, "me/voice/agents") => Some(Route::Agents),
        (&Method::POST, "me/voice/ready") => Some(Route::Ready),
        (&Method::GET, "admin/voice") => Some(Route::Service),
        (&Method::PUT, "admin/voice") => Some(Route::Connect),
        (&Method::DELETE, "admin/voice") => Some(Route::Disconnect),
        (&Method::PUT, "admin/voice/first") => Some(Route::First),
        (&Method::POST, "admin/voice/test") => Some(Route::Test),
        (&Method::GET, _) => super::segment(local.strip_prefix("me/voice/actions/")?).map(Route::Receipt),
        (&Method::DELETE, _) => super::segment(local.strip_prefix("me/voice/actions/")?).map(Route::Undo),
        (&Method::POST, _) => {
            let agent = local.strip_prefix("me/voice/agents/")?.strip_suffix("/sample")?;
            super::segment(agent).map(Route::Sample)
        }
        (&Method::PUT, _) if local.starts_with("admin/voice/owner/") => {
            super::segment(local.strip_prefix("admin/voice/owner/")?).map(Route::Owner)
        }
        (&Method::PUT, _) => super::segment(local.strip_prefix("me/voice/agents/")?).map(Route::Change),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Live => return Ok(live(api, call).await),
        Route::Availability => availability(api, &call.parts).await,
        Route::Agents => agents::agents(api, &call.parts).await,
        Route::Ready => ready::ready(api, &call.parts).await,
        Route::Change(agent) => agents::change(api, &mut call, agent).await,
        Route::Sample(agent) => sample::sample(api, &mut call, agent).await,
        Route::Receipt(id) => actions::receipt(api, &call.parts, id).await,
        Route::Undo(id) => actions::undo(api, &call.parts, id).await,
        Route::Service => owner::service(api, &call.parts).await,
        Route::Connect => owner::connect(api, &mut call).await,
        Route::Disconnect => owner::disconnect(api, &call.parts).await,
        Route::First => owner::first(api, &mut call).await,
        Route::Owner(agent) => private::change(api, &mut call, agent).await,
        Route::Test => owner::test(api, &call.parts).await,
    };
    Ok(finish(Private::After, result))
}

fn refusal(found: &Found, saves: bool) -> Option<(&'static str, String)> {
    if let Some(refusal) = &found.refusal {
        return Some((refusal.code, refusal.words.clone()));
    }
    let about = found.agent.about();
    (!found.allowed || saves && !found.saves).then(|| {
        let words = voice::agree(&about.name, &about.destination);
        ("voice_consent_required", words)
    })
}

async fn starts<S: Services>(api: &Arc<Api<S>>, reader: String, book: Option<String>) -> Result<bool, Stop> {
    let Some(book) = book else { return Ok(false) };
    let starts = api
        .db(move |store| store.read(|db| S::AiVoice::starts::<Ports<S>>(db, &reader, &book)))
        .await?;
    Ok(starts)
}

async fn availability<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = agents::reader(api, parts).await?;
    let listed = agents::listed(api, &reader).await?;
    let picked = listed.pick(None);
    let refusal = match &picked {
        Some(_) if listed.off() => Some(("voice_off", voice::OFF.to_owned())),
        None => Some(("codex_voice_unavailable", voice::NONE.to_owned())),
        Some(picked) => refusal(&picked.found, false),
    };
    let blocked = refusal
        .as_ref()
        .is_some_and(|(code, _)| *code != "voice_consent_required");
    let opens = picked.as_ref().filter(|_| !blocked);
    let opens = opens.map(|picked| picked.found.agent.abilities().opens);
    let book = query(&parts.uri, "book").filter(|_| opens.is_some());
    let starts = starts(api, reader, book).await?;
    let mut told = json!({
        "available": refusal.is_none(),
        "account": picked.map_or_default(|picked| agents::named(picked.found.agent.about(), language(parts))),
        "code": refusal.as_ref().map(|r| r.0),
        "reason": refusal.map(|r| r.1),
    });
    if let (true, Some(opens), Some(told)) = (starts, opens, told.as_object_mut()) {
        told.insert("purposes".to_owned(), agents::purposes().into());
        told.insert("speaksFirst".to_owned(), opens.into());
    }
    Ok(ok(&told))
}

struct Connection {
    trusted: bool,
    refused: Option<&'static str>,
    token: Option<Token>,
    served: bool,
}

async fn live<S: Services>(api: &Arc<Api<S>>, mut call: Call) -> Response {
    let token = cookie(&call.parts.headers, READER_COOKIE).map(|t| Token::of(&call.parts, t.to_owned()));
    let served = api.serves_books().await;
    let upgrade = match WebSocketUpgrade::from_request_parts(&mut call.parts, &()).await {
        Ok(upgrade) => upgrade,
        Err(refused) => return refused.into_response(),
    };
    let refused = match access::of(&call.parts) {
        Ok(admitted) => admitted.refused(),
        Err(error) => return failure(&error),
    };
    let connection = Connection {
        trusted: trusted(api, &call.parts),
        refused,
        token,
        served,
    };
    let api = Arc::clone(api);
    socket::limited(upgrade).on_upgrade(move |ws| {
        socket::run(ws, socket::Timing::default(), move |mut socket| async move {
            let talking = (connection.trusted && connection.refused.is_none()).then(|| api.activity.talk());
            session(&api, connection, &mut socket).await;
            drop(talking);
        })
    })
}

async fn session<S: Services>(api: &Arc<Api<S>>, connection: Connection, socket: &mut Socket) {
    if !connection.trusted {
        return closed(socket, voice::session::POLICY, "untrusted_origin").await;
    }
    let Some((token, reader)) = admitted(api, &connection, socket).await else {
        return;
    };
    let Some(open) = asked::<S>(socket).await else {
        return;
    };
    let Some(picked) = chosen(api, &reader, &open, socket).await else {
        return;
    };
    picked.found.agent.stand_by(&reader);
    let held = token.clone();
    let found = match fence(api, token, &open).await {
        Ok(found) => found,
        Err(Fence::Denied(code)) => return refused::<S>(socket, code).await,
        Err(Fence::Thrown) => return failed(socket, "the reader's place").await,
    };
    let tasks = match api.threads() {
        Ok(threads) => Arc::clone(threads.tasks()),
        Err(_) => return failed(socket, "the tasks").await,
    };
    let brief = briefed(&found, picked.found.agent.as_ref());
    let recap = recapped(&found, open.purpose).await;
    if open.purpose.is_some() && recap.is_none() {
        return refused::<S>(socket, purpose::NOTHING_READ).await;
    }
    let past = match chat::past(api, &reader, &open, picked.found.agent.as_ref()).await {
        Ok(past) => past,
        Err(Stop::Fail(Error::Failure(code))) => return refused::<S>(socket, code).await,
        Err(_) => return failed(socket, "the chat so far").await,
    };
    let Ok(id) = wordperch_store::uuid() else {
        return failed(socket, "an id").await;
    };
    let (_ledger, known) = chat::remembered(api, &reader, &open, past.saves.is_some(), &id)
        .await
        .unzip();
    let backing = backing(api, &held, &open, &picked, &past).await;
    let reading = reading::<S>(tasks.store(), held, &reader, &open, &picked.found.agent.about().id);
    let cards = shows_cards::<S>(tasks.store(), &reader, &open);
    let talk = Talk::<S> {
        id,
        known: known.flatten(),
        tasks,
        agent: picked.found.agent,
        backing,
        reader,
        book: open.book,
        title: found.title,
        passage: found.passage,
        read: found.read,
        brief: brief.await,
        ahead: found.ahead,
        saves: past.saves,
        thread: open.thread,
        earlier: past.earlier,
        model: past.model,
        shows: open.shows,
        thinks: open.thinks,
        cards,
        spoken: open.spoken,
        language: open.language,
        voice: picked.voice,
        actions: open.actions,
        floor: api.floor.clone(),
        numbered: open.numbered,
        reading,
        live: open.live,
        pages: open.pages,
        purpose: recap,
        limits: voice::session::Limits::default(),
    };
    begin(api, talk, socket).await;
}

pub(in crate::api) fn shows_cards<S: Services>(
    store: &wordperch_store::Store,
    reader: &str,
    open: &voice::Open,
) -> bool {
    open.cards
        && store
            .read(|db| super::helpers::may_be_asked::<S>(db, reader))
            .unwrap_or(false)
}

async fn begin<S: Services>(api: &Api<S>, talk: Talk<S>, socket: &mut Socket) {
    super::tidying::step_aside(api, &talk.reader).await;
    S::AiVoiceSession::talk::<Ports<S>>(talk, socket).await;
}

pub(in crate::api) fn briefed(
    found: &About,
    agent: &dyn VoiceAgent,
) -> impl Future<Output = Option<String>> + Send + use<> {
    let able = agent.abilities();
    let known = found.read.clone().zip(found.near);
    let known = known.filter(|_| able.hands_off || able.tools);
    let title = found.title.clone();
    let writing = known.map(|(read, near)| tokio::task::spawn_blocking(move || brief(&read, near, &title)));
    async move { writing?.await.ok().flatten() }
}

pub(in crate::api) fn recapped(
    found: &About,
    purpose: Option<Purpose>,
) -> impl Future<Output = Option<Recap>> + Send + use<> {
    let known = purpose.zip(found.read.clone().zip(found.near));
    let (since, title, written) = (found.since, found.title.clone(), found.written.clone());
    let writing = known.map(|(purpose, (read, near))| {
        tokio::task::spawn_blocking(move || {
            let words = catch_up(&read, near, since, &title)?;
            let words = [Some(words), written]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n\n");
            Some(Recap { purpose, words })
        })
    });
    async move { writing?.await.ok().flatten() }
}

async fn refused<S: Services>(socket: &Socket, code: &'static str) {
    S::AiVoiceSession::deny(socket, code, voice::passage_words(code)).await;
}

async fn failed(socket: &Socket, part: &str) {
    tracing::warn!(part, "a live talk could not be prepared");
    closed(socket, voice::session::INTERNAL, "").await;
}

async fn closed(socket: &Socket, code: u16, words: &str) {
    drop(socket.outgoing.send(Outgoing::Close(code, words.to_owned())).await);
}

async fn backing<S: Services>(
    api: &Arc<Api<S>>,
    token: &Token,
    open: &voice::Open,
    picked: &Picked,
    past: &chat::Past<S>,
) -> Option<Arc<dyn voice::session::Backing>> {
    if !helper::answers_for(picked.found.agent.abilities()) {
        return None;
    }
    let about = helper::About {
        book: open.book.clone(),
        thread: open.thread.clone(),
        saves: past.saves.is_some(),
    };
    helper::helper(api, token, about, past.picks.clone(), &past.earlier).await
}

fn reading<S: Services>(
    store: &Arc<wordperch_store::Store>,
    token: Token,
    reader: &str,
    open: &voice::Open,
    agent: &str,
) -> voice::session::Reading {
    let (store, who, agent) = (Arc::clone(store), reader.to_owned(), agent.to_owned());
    let lost = move || {
        store
            .read(|db| agents::lost::<S>(db, &token, &who, &agent))
            .unwrap_or(Some(voice::session::Lost::SignIn))
    };
    voice::session::Reading {
        href: open.href.clone(),
        offset: open.offset,
        until: open.until,
        tracked: open.tracked,
        lost: Arc::new(lost),
    }
}

async fn asked<S: Services>(socket: &mut Socket) -> Option<voice::Open> {
    let first = match tokio::time::timeout(OPENING, socket.incoming.recv()).await {
        Ok(None) => return None,
        Ok(Some(frame)) => Some(frame),
        Err(_) => None,
    };
    let text = match &first {
        Some(Incoming::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    match voice::opening(text) {
        Opening::Open(open) => return Some(open),
        Opening::Denied(code, words) => S::AiVoiceSession::deny(socket, code, words).await,
        Opening::Dropped => {}
    }
    None
}

async fn admitted<S: Services>(api: &Arc<Api<S>>, connection: &Connection, socket: &Socket) -> Option<(Token, String)> {
    let token = connection.token.clone().filter(|_| connection.served);
    if connection.refused == Some("permission_denied") {
        S::AiVoiceSession::deny(socket, "permission_denied", voice::AI_OFF).await;
        return None;
    }
    let token = token.filter(|_| connection.refused.is_none());
    let held = token.clone();
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, held.as_deref(), false, now()))
        .await;
    if let (Some(token), Ok(grant)) = (token, grant) {
        return Some((token, grant.id));
    }
    S::AiVoiceSession::deny(socket, "sign_in_required", voice::SIGN_IN).await;
    None
}

async fn chosen<S: Services>(api: &Arc<Api<S>>, reader: &str, open: &voice::Open, socket: &Socket) -> Option<Picked> {
    let asked = open.agent.as_deref();
    let Ok(listed) = agents::listed(api, reader).await else {
        failed(socket, "the voices").await;
        return None;
    };
    let Some(picked) = listed.pick(asked) else {
        let (code, words) = match asked {
            Some(_) => ("voice_agent_not_found", voice::NO_SUCH_AGENT),
            None => ("codex_voice_unavailable", voice::NONE),
        };
        S::AiVoiceSession::deny(socket, code, words).await;
        return None;
    };
    let refused = if listed.off() {
        Some(("voice_off", voice::OFF.to_owned()))
    } else {
        refusal(&picked.found, open.saves)
    };
    if let Some((code, words)) = refused {
        S::AiVoiceSession::deny(socket, code, &words).await;
        return None;
    }
    Some(picked)
}

enum Fence {
    Denied(&'static str),
    Thrown,
}

#[derive(Default)]
pub(in crate::api) struct About {
    pub(in crate::api) title: String,
    passage: String,
    read: Option<Scope>,
    near: Option<Near>,
    since: Since,
    ahead: Ahead,
    written: Option<String>,
}

async fn fence<S: Services>(api: &Arc<Api<S>>, token: Token, open: &voice::Open) -> Result<About, Fence> {
    let thrown = |stop: Stop| match stop {
        Stop::Fail(Error::Failure(code)) => Fence::Denied(code),
        Stop::Fail(_) | Stop::Reply(_) | Stop::Library(_) => Fence::Thrown,
    };
    let reader = super::catalog::reader(api, Some(token), false).await.map_err(thrown)?;
    let Some(book) = open.book.clone() else {
        return Ok(About::default());
    };
    if !voice::place_valid(&open.href, open.offset) {
        return Err(Fence::Denied("invalid_question"));
    }
    let title = super::book::with_book_titled(api, &reader, &book)
        .await
        .map_err(thrown)?;
    let edition = if open.shows || open.saves || open.purpose.is_some() {
        super::books::edition(api, &reader, &book).await.ok()
    } else {
        None
    };
    let (id, open) = (reader.grant.id.clone(), open.clone());
    let about = api
        .db(move |store| store.read(|db| about::<S>(db, &id, (&book, edition.as_deref()), &open)))
        .await
        .map_err(|e| thrown(Stop::Fail(e)))?;
    Ok(About {
        title: wordperch_core::utf16::take(&title, 200).into_owned(),
        ..about
    })
}

pub(in crate::api) fn about<S: Services>(
    db: &rusqlite::Connection,
    reader: &str,
    (book, edition): (&str, Option<&str>),
    open: &voice::Open,
) -> wordperch_store::Result<About> {
    let passage = S::AiVoice::passage::<Ports<S>>(db, reader, book, &open.href, open.offset)?;
    let Some(edition) = edition else {
        if open.purpose.is_some() {
            return Err(Error::Failure("book_not_prepared"));
        }
        return Ok(About {
            passage,
            ..About::default()
        });
    };
    let read = S::AiScope::read_scope::<Ports<S>>(db, reader, edition, book)?;
    let near = if open.shows || open.purpose.is_some() {
        S::AiVoice::near::<Ports<S>>(db, edition, &open.href, open.offset, &read)?
    } else {
        None
    };
    let ahead = if open.shows {
        S::AiVoice::ahead::<Ports<S>>(db, reader, edition)?
    } else {
        Ahead::default()
    };
    let since = if open.purpose.is_none() {
        Since::default()
    } else if near.is_none() {
        return Err(Error::Failure(purpose::NOTHING_READ));
    } else {
        let place = voice::Place {
            href: open.href.clone(),
            offset: open.offset,
        };
        S::AiVoice::since::<Ports<S>>(db, reader, edition, &place, &read)?
    };
    let written = if open.purpose == Some(Purpose::CatchUp) {
        let place = voice::Place {
            href: open.href.clone(),
            offset: open.offset,
        };
        let whose = Whose { reader, book, edition };
        S::AiReturning::aloud::<Ports<S>>(db, whose, &place)?
    } else {
        None
    };
    Ok(About {
        written,
        title: String::new(),
        passage,
        read: Some(read),
        near,
        since,
        ahead,
    })
}

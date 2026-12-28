use std::sync::Arc;
use std::time::Duration;

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use tokio::time::Instant;
use wordperch_accounts_api::display::{Display as _, Lent};
use wordperch_accounts_api::reader::Grant;
use wordperch_contract::types::{
    DisplayPhone, DisplayStateInput, DisplayWaiting, RemoteCommand, RemoteFilm, RemoteHandoff, RemoteScreen,
    RemoteScreens, RemoteTrack,
};
use wordperch_reading_api::remote::{Now, Remote as _, Report, Request};
use wordperch_store::Error;

use super::super::Api;
use super::super::account::{Call, Stop, act, no_content, ok, personal, token, trusted, untrusted};
use super::super::catalog::reader;
use super::super::diagnostics::Waited;
use super::super::support::query;
use super::live::{Line, Live};
use super::{book_known, invalid};
use crate::Services;
use crate::api::access::Token;
use crate::api::book::in_edition;

const TV_WAITS: u64 = 15;
const PHONE_WAITS: u64 = 25;
const STATE_BYTES: usize = 16_384;
const LAPSES: i64 = 21;
const MOST_TRACKS: usize = 24;
const TAKES: [&str; 5] = ["showing", "handoff", "card", "film", "goes-on"];
const HANDED: [&str; 6] = ["note", "draft", "chat", "list", "source", "problem"];
const AIMED: [&str; 3] = ["note", "draft", "chat"];

struct Wait {
    after: Option<String>,
    known: Option<String>,
    until: Instant,
}

fn wait(parts: &Parts, most: u64) -> Result<Wait, Stop> {
    let given = |name| match query(&parts.uri, name).filter(|text| !text.is_empty()) {
        Some(text) if text.len() > 64 => Err(invalid()),
        text => Ok(text),
    };
    let (after, known) = (given("after")?, given("known")?);
    let seconds = match query(&parts.uri, "wait") {
        None => 0,
        Some(wait) => wait.parse::<u64>().map_err(|_| invalid())?.min(most),
    };
    Ok(Wait {
        after,
        known,
        until: Instant::now() + Duration::from_secs(seconds),
    })
}

async fn changed(live: &Live, reader: &Line, known: Option<&str>) {
    match known {
        Some(known) => drop(live.marked_other_than(reader, known).await),
        None => std::future::pending().await,
    }
}

fn waited(mut reply: Response, waited: Duration) -> Response {
    reply.extensions_mut().insert(Waited(waited));
    reply
}

fn requests(waiting: Vec<Request>) -> Vec<RemoteCommand> {
    waiting
        .into_iter()
        .map(|request| RemoteCommand {
            id: request.id,
            action: request.action,
        })
        .collect()
}

pub(super) async fn commands<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, true).await?;
    let Wait { after, known, until } = wait(parts, TV_WAITS)?;
    let reader = reader(api, token.clone(), true).await?;
    let device = reader
        .device
        .clone()
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    let tv = api.live.tv(&device, &reader.grant.id);
    let mut seen = tv.line.version();
    let id = device.clone();
    let (mut waiting, mut ai) = in_edition(api, &reader, move |db, user, now| {
        let waiting = S::ReadingRemote::hold(db, &id, user, after.as_deref(), now)?;
        Ok((waiting, S::AccountsDisplay::lends_ai(db, &id)?))
    })
    .await?;
    let started = Instant::now();
    let line = api.live.reader(&reader.grant.id);
    if waiting.is_empty()
        && tv.knows(ai)
        && let Some(_place) = api.live.place(&tv.line)
    {
        while waiting.is_empty() {
            tokio::select! {
                () = tv.line.moved_from(seen) => {}
                () = changed(&api.live, &line, known.as_deref()) => break,
                () = tokio::time::sleep_until(until) => break,
                () = api.config.upkeep.closing.begun() => break,
            }
            seen = tv.line.version();
            let id = device.clone();
            let lent;
            (waiting, lent) = act(api, token.clone(), true, false, move |db, grant, now| {
                let waiting = S::ReadingRemote::waiting(db, &id, &grant.id, now)?;
                Ok((waiting, S::AccountsDisplay::lends_ai(db, &id)?))
            })
            .await?;
            if std::mem::replace(&mut ai, lent) != lent {
                break;
            }
        }
    }
    tv.says(ai);
    let reply = DisplayWaiting {
        commands: requests(waiting),
        server: api.live.boot().to_owned(),
        takes: TAKES.map(str::to_owned).to_vec(),
        changed: Some(api.live.mark(&line)),
        ai: ai.map(Lent::any),
        ai_by_use: ai.map(Lent::by_use),
    };
    Ok(waited(ok(&reply), started.elapsed()))
}

fn named(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn marked(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn handed(handoff: &RemoteHandoff) -> bool {
    let web = |link: &str| {
        link.len() <= 2_000
            && link.strip_prefix("https://").is_some_and(|rest| !rest.is_empty())
            && !link.contains(|c: char| c.is_whitespace() || c.is_control())
    };
    named(&handoff.id)
        && HANDED.contains(&handoff.kind.as_str())
        && handoff.title.as_ref().is_none_or(|title| title.len() <= 2_000)
        && handoff.link.is_some() == (handoff.kind == "source")
        && handoff.link.as_deref().is_none_or(web)
        && handoff.book_id.as_deref().is_none_or(marked)
        && handoff.target.as_deref().is_none_or(marked)
        && (handoff.book_id.is_some() || handoff.kind != "list")
        && (handoff.target.is_some() || handoff.kind != "draft")
        && (handoff.target.is_none() || AIMED.contains(&handoff.kind.as_str()))
}

fn tracks(all: &[RemoteTrack]) -> bool {
    let short = |text: &Option<String>| text.as_ref().is_none_or(|text| text.len() <= 400);
    all.len() <= MOST_TRACKS
        && all
            .iter()
            .all(|one| named(&one.id) && short(&one.name) && short(&one.language))
}

fn filmed(film: &RemoteFilm) -> bool {
    marked(&film.work)
        && film.title.len() <= 2_000
        && film.series.as_ref().is_none_or(|series| series.len() <= 2_000)
        && film.position_ms >= 0
        && film.duration_ms.is_none_or(|length| length >= 0)
        && tracks(&film.sounds)
        && tracks(&film.subtitles)
        && [&film.sound, &film.subtitle].into_iter().flatten().all(|id| named(id))
}

fn small(state: &DisplayStateInput) -> bool {
    let fits = |text: &Option<String>, most: usize| text.as_deref().is_none_or(|text| text.len() <= most);
    let field = state
        .field
        .as_ref()
        .is_none_or(|field| named(&field.id) && field.label.len() <= 400 && field.text.len() <= 8_000);
    field
        && state.showing.as_deref().is_none_or(marked)
        && state.handoff.as_ref().is_none_or(handed)
        && state.film.is_some() == (state.mode == "film")
        && state.film.as_ref().is_none_or(filmed)
        && fits(&state.title, 2_000)
        && fits(&state.chapter, 2_000)
        && state.can.len() <= 24
        && state.can.iter().all(|skill| skill.len() <= 24)
}

fn count(value: Option<i64>) -> Result<Option<i32>, Stop> {
    value.map(|n| i32::try_from(n).map_err(|_| invalid())).transpose()
}

pub(super) async fn state<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = token(api, &call.parts, true).await?;
    let state: DisplayStateInput = call.json(STATE_BYTES, "invalid_display_request").await?;
    if !small(&state) {
        return Err(invalid());
    }
    let reader = reader(api, token, true).await?;
    let device = reader
        .device
        .clone()
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    book_known(api, &reader, &device, state.book_id.as_deref()).await?;
    count(state.section)?;
    let report = Report {
        mode: state.mode.clone(),
        book_id: state.book_id.clone(),
        edition_id: state.edition_id.clone(),
        title: state.title.clone(),
        chapter: state.chapter.clone(),
        href: state.href.clone(),
        offset: count(state.offset)?,
        playing: state.playing,
    };
    let id = device.clone();
    in_edition(api, &reader, move |db, user, now| {
        S::ReadingRemote::told(db, &id, user, &report, now)
    })
    .await?;
    api.live.shows(&device, &reader.grant.id, Some(state));
    Ok(no_content())
}

pub(super) async fn left<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let token = token(api, parts, true).await?;
    let reader = reader(api, token, true).await?;
    let device = reader
        .device
        .clone()
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    let id = device.clone();
    in_edition(api, &reader, move |db, _, _| S::ReadingRemote::left(db, &id)).await?;
    api.live.shows(&device, &reader.grant.id, None);
    Ok(no_content())
}

pub(super) async fn near<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, true).await?;
    let reader = reader(api, token, true).await?;
    if reader.device.is_none() {
        return Err(Stop::Fail(Error::Failure("sign_in_required")));
    }
    Ok(ok(&DisplayPhone {
        near: api.live.phones.near(&reader.grant.id),
    }))
}

type Wished = (bool, bool, Lent, Option<bool>);

struct Screens {
    reader: String,
    seen: u64,
    all: Vec<Now>,
    first: Vec<String>,
    lending: Vec<(String, Lent)>,
    by_use: bool,
    lapses: Option<i64>,
}

fn screens<S: Services>(db: &Connection, reader: &str, seen: u64, now: i64) -> wordperch_store::Result<Screens> {
    let mut all = Vec::new();
    for device in S::AccountsDisplay::list(db, reader, now)? {
        match S::ReadingRemote::now(db, reader, &device.id, now) {
            Ok(found) => all.push(found),
            Err(Error::Failure(_)) => {}
            Err(e) => return Err(e),
        }
    }
    let on = all.iter().filter(|tv| tv.live).filter_map(|tv| tv.updated_at);
    Ok(Screens {
        lapses: on.min().map(|at| (at + LAPSES - now).max(1)),
        reader: reader.to_owned(),
        seen,
        all,
        first: S::AccountsDisplay::asking_first(db, reader)?,
        lending: S::AccountsDisplay::lending_ai(db, reader)?,
        by_use: S::AccountsDisplay::pays_by_use(db, reader)?,
    })
}

fn screen(now: Now, state: Option<Arc<DisplayStateInput>>, (asks, ask_first, ai, ai_by_use): Wished) -> RemoteScreen {
    let state = state.filter(|state| now.live && state.book_id == now.book_id);
    let state = state.as_deref();
    let shown = now.live;
    RemoteScreen {
        device_id: now.device_id,
        device: now.device,
        live: now.live,
        mode: now.mode.filter(|_| shown),
        book_id: now.book_id.filter(|_| shown),
        edition_id: state.and_then(|s| s.edition_id.clone()),
        title: now.title.filter(|_| shown),
        chapter: state.and_then(|s| s.chapter.clone()).or(now.chapter.filter(|_| shown)),
        section: state.and_then(|s| s.section),
        href: now.href.filter(|_| shown),
        offset: now.offset.filter(|_| shown).map(i64::from),
        percent: state.and_then(|s| s.percent),
        playing: now.playing.filter(|_| shown),
        speed: state.and_then(|s| s.speed),
        slowest: state.and_then(|s| s.slowest),
        fastest: state.and_then(|s| s.fastest),
        saved: state.and_then(|s| s.saved),
        bookmarked: state.and_then(|s| s.bookmarked),
        can: state.map_or_else(Vec::new, |s| s.can.clone()),
        field: state.and_then(|s| s.field.clone()),
        showing: state.and_then(|s| s.showing.clone()),
        handoff: state.and_then(|s| s.handoff.clone()),
        film: state.and_then(|s| s.film.clone()),
        passage: now.passage.filter(|_| shown),
        passage_start: now.passage_start.filter(|_| shown).map(i64::from),
        passage_end: now.passage_end.filter(|_| shown).map(i64::from),
        updated_at: now.updated_at,
        asks,
        ask_first,
        ai: Some(ai.any()),
        ai_by_use,
    }
}

async fn around<S: Services>(api: &Arc<Api<S>>, parts: &Parts, token: Option<Token>) -> Result<Screens, Stop> {
    let look = || {
        let server = Arc::clone(api);
        move |db: &Connection, grant: &Grant, now: i64| {
            if grant.key {
                return Err(Error::Failure("sign_in_required"));
            }
            let seen = server.live.reader(&grant.id).version();
            screens::<S>(db, &grant.id, seen, now)
        }
    };
    match act(api, token, false, false, look()).await {
        Err(Stop::Fail(Error::Failure("no_library" | "upstream_key_rejected"))) => {
            personal(api, parts, false, false, look()).await
        }
        found => found,
    }
}

pub(super) async fn devices<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = token(api, parts, false).await?;
    let Wait { after, known, until } = wait(parts, PHONE_WAITS)?;
    let started = Instant::now();
    let mut held = Duration::ZERO;
    let (mut place, mut ending) = (None, false);
    let phone = query(&parts.uri, "input").as_deref() == Some("1");
    let mut here = None;
    loop {
        let found = around(api, parts, token.clone()).await?;
        let lives: String = found.all.iter().map(|tv| if tv.live { '1' } else { '0' }).collect();
        let asked = found
            .all
            .iter()
            .map(|tv| api.live.asks.open(&tv.device_id, &found.reader));
        let asked: Vec<bool> = asked.collect();
        let asks: String = asked.iter().map(|asks| if *asks { '1' } else { '0' }).collect();
        let version = format!("{}-{}-{lives}-{asks}", api.live.boot(), found.seen);
        let line = api.live.reader(&found.reader);
        if phone && here.is_none() {
            here = Some(api.live.phones.here(&found.reader));
        }
        let mark = api.live.mark(&line);
        let waits = known.as_ref().is_none_or(|known| *known == mark)
            && !ending
            && after.as_ref() == Some(&version)
            && Instant::now() < until;
        if waits && place.is_none() {
            place = api.live.place(&line);
        }
        if !waits || place.is_none() {
            let all = found.all.into_iter().zip(asked).map(|(now, asks)| {
                let state = api.live.state(&now.device_id, &found.reader);
                let first = found.first.contains(&now.device_id);
                let lent = found.lending.iter().find(|(id, _)| *id == now.device_id);
                let ai = lent.map_or(Lent::Nothing, |(_, lent)| *lent);
                let by_use = found.by_use.then_some(ai.by_use());
                screen(now, state, (asks, first, ai, by_use))
            });
            let reply = RemoteScreens {
                version,
                devices: all.collect(),
                changed: Some(mark),
            };
            return Ok(waited(ok(&reply), held));
        }
        let lapse = found.lapses.and_then(|seconds| u64::try_from(seconds).ok());
        let next = lapse.map_or(until, |seconds| {
            until.min(Instant::now() + Duration::from_secs(seconds))
        });
        let next = if asked.contains(&true) {
            next.min(Instant::now() + super::turn::PATIENCE)
        } else {
            next
        };
        tokio::select! {
            () = line.moved_from(found.seen) => {}
            () = changed(&api.live, &line, known.as_deref()) => {}
            () = tokio::time::sleep_until(next) => {}
            () = api.config.upkeep.closing.begun() => ending = true,
        }
        held = started.elapsed();
    }
}

pub(super) fn able<S: Services>(api: &Api<S>, device: &str, reader: &str, action: &str) -> wordperch_store::Result<()> {
    let Some(skill) = S::ReadingRemote::skill(action) else {
        return Ok(());
    };
    let state = api.live.state(device, reader);
    if !state
        .as_ref()
        .is_some_and(|state| state.can.iter().any(|can| can == skill))
    {
        return Err(Error::Failure("display_cannot"));
    }
    let answered = action.strip_prefix("took:").is_some_and(|id| {
        state
            .as_ref()
            .and_then(|state| state.handoff.as_ref())
            .is_none_or(|h| h.id != id)
    });
    if answered {
        return Err(Error::Failure("display_cannot"));
    }
    let open = state
        .as_ref()
        .and_then(|state| state.field.as_ref())
        .map(|field| field.id.as_str());
    match S::ReadingRemote::field_of(action) {
        Some(field) if open != Some(field) => Err(Error::Failure("display_field_closed")),
        _ => Ok(()),
    }
}

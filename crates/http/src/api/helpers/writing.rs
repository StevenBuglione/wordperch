use std::result::Result as Std;
use std::sync::Arc;
use std::time::Instant;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse as _, Response};
use wordperch_contract::types as t;
use wordperch_core::reading::shared::is_uuid;
use wordperch_creations_api::format::When;
use wordperch_creations_api::run::{Because, Pressed, Screen};
use wordperch_helpers_api::{Cause, Clock, Edit, Helper, Helpers as _, New, Outcome, Refused, Settle, State};
use wordperch_store::{Connection, Error, Result, now};

use super::pages::{INVALID, Made, ahead, allowed, bare, fingerprint, made, page_of, zone};
use super::told::lost;
use super::{Opened, asking, opened};
use super::{diary, shelving};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, personal};
use crate::api::ai::{again, trust};
use crate::api::support::private;

const LARGEST: usize = 16_384;
const SMALL: usize = 512;

const fn refusal(refused: &Refused) -> Error {
    Error::Failure(match refused {
        Refused::Unreadable => INVALID,
        Refused::TooMany => "helpers_full",
        Refused::Gone => "helper_not_found",
        Refused::Changed => "helper_changed",
        Refused::Enough => "helper_enough",
    })
}

fn done() -> Response {
    let mut reply = StatusCode::NO_CONTENT.into_response();
    private(reply.headers_mut());
    reply
}

pub(super) async fn keep<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Std<Response, Stop> {
    trust(api, &call.parts)?;
    let asked: t::HelperKeep = call.json(LARGEST, INVALID).await.map_err(again)?;
    if !is_uuid(&asked.operation_id) {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    }
    let opened = opened(api, &call.parts, false).await?;
    let (opened, id) = api
        .db(move |store| {
            let id = store.write(|tx| kept::<S>(tx, &opened, &asked))?;
            Ok((opened, id))
        })
        .await?;
    page_of(api, opened, id).await
}

fn kept<S: Services>(db: &Connection, opened: &Opened, asked: &t::HelperKeep) -> Result<String> {
    opened.check::<S>(db)?;
    let principal = opened.reader.grant.id.as_str();
    let now = now();
    let clock = Clock {
        zone: &asked.zone,
        language: opened.language,
        pace: opened.asked_pace,
    };
    if !S::Helpers::set_clock(db, principal, &clock, now)? {
        return Err(Error::Failure(INVALID));
    }
    let zone = zone::<S>(db, principal)?;
    let here = opened.here::<S>(db, &zone, zone.day_of(now));
    let made = made::<S>(&asked.example, opened.language)?.turned(&asked.changes, &here.own, opened.language)?;
    if !lost(&here.own, made.said()).is_empty() {
        return Err(Error::Failure(INVALID));
    }
    if fingerprint(&made) != asked.fingerprint {
        return Err(Error::Failure("helper_changed"));
    }
    let new = New {
        principal,
        example: Some(&asked.example),
        file: &made.file,
        chosen: &made.chosen,
        on_tv: false,
        operation: &asked.operation_id,
        now,
    };
    let helper = S::Helpers::keep(db, &new)?.map_err(|refused| refusal(&refused))?;
    Ok(helper.id)
}

fn single(edit: &t::HelperEdit) -> bool {
    let given = [
        edit.changes.is_some(),
        edit.back_to.is_some(),
        edit.on.is_some(),
        edit.on_tv.is_some(),
        edit.messages.is_some(),
    ];
    let asked = given.into_iter().filter(|given| *given).count();
    let shown = edit.from.is_some() || edit.to.is_some();
    asked == 1 && (edit.changes.is_some() || !shown) && edit.messages.is_none_or(|messages| (1..=3).contains(&messages))
}

fn turned<S: Services>(
    db: &Connection,
    opened: &Opened,
    helper: &Helper,
    (changes, edit): (&[t::HelperChange], &t::HelperEdit),
) -> Result<Option<Made>> {
    let made = Made::of::<S>(helper)?;
    let current = fingerprint(&made);
    if edit.to.as_ref() == Some(&current) {
        return Ok(None);
    }
    if edit.from.as_ref().is_some_and(|from| *from != current) {
        return Err(Error::Failure("helper_changed"));
    }
    let zone = zone::<S>(db, &helper.principal)?;
    let here = opened.here::<S>(db, &zone, zone.day_of(now()));
    let suggested = edit.to.is_some();
    let told = S::Helpers::reader(db, &helper.principal)?.language;
    let language = told.filter(|_| suggested).unwrap_or(opened.language);
    let made = made.turned(changes, &here.own, language)?;
    if edit.to.as_ref().is_some_and(|to| *to != fingerprint(&made)) {
        return Err(Error::Failure("helper_changed"));
    }
    Ok(Some(made))
}

fn edited<S: Services>(db: &Connection, opened: &Opened, id: &str, edit: &t::HelperEdit) -> Result<()> {
    opened.check::<S>(db)?;
    let principal = opened.reader.grant.id.as_str();
    let helper = opened.one::<S>(db, id)?;
    let now = now();
    if edit.on_tv.is_some() && diary::writes(&Made::of::<S>(&helper)?.creation) {
        return Err(Error::Failure(INVALID));
    }
    let turned = match &edit.changes {
        None => None,
        Some(changes) => match turned::<S>(db, opened, &helper, (changes, edit))? {
            Some(made) => Some(made),
            None => return Ok(()),
        },
    };
    let state = |on: bool| if on { State::On } else { State::Paused };
    let edit = turned
        .as_ref()
        .map(|made| Edit::Words {
            file: &made.file,
            chosen: &made.chosen,
        })
        .or_else(|| edit.back_to.map(Edit::Back))
        .or_else(|| edit.on.map(|on| Edit::State(state(on))))
        .or_else(|| edit.on_tv.map(Edit::OnTv))
        .or_else(|| edit.messages.map(Edit::Messages))
        .ok_or(Error::Failure(INVALID))?;
    if matches!(edit, Edit::State(State::On)) {
        diary::start_afresh::<S>(db, &helper)?;
    }
    S::Helpers::edit(db, principal, id, edit, now)?.map_err(|refused| refusal(&refused))?;
    Ok(())
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Std<Response, Stop> {
    trust(api, &call.parts)?;
    let edit: t::HelperEdit = call.json(LARGEST, INVALID).await.map_err(again)?;
    if !single(&edit) {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    }
    let opened = opened(api, &call.parts, false).await?;
    let (opened, id) = api
        .db(move |store| {
            store.write(|tx| edited::<S>(tx, &opened, &id, &edit))?;
            Ok((opened, id))
        })
        .await?;
    page_of(api, opened, id).await
}

pub(super) async fn remove<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Std<Response, Stop> {
    trust(api, parts)?;
    personal(api, parts, false, true, move |db, grant, _| {
        if S::Helpers::remove(db, &grant.id, &id)? {
            Ok(())
        } else {
            Err(Error::Failure("helper_not_found"))
        }
    })
    .await?;
    Ok(done())
}

pub(super) async fn close_offer<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Std<Response, Stop> {
    trust(api, parts)?;
    personal(api, parts, false, true, |db, grant, now| {
        S::Helpers::close_offer(db, &grant.id, now)
    })
    .await?;
    Ok(done())
}

pub(super) async fn clock<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Std<Response, Stop> {
    trust(api, &call.parts)?;
    let given: t::HelperClock = call.json(SMALL, INVALID).await.map_err(again)?;
    let (language, pace) = asking(&call.parts);
    personal(api, &call.parts, false, true, move |db, grant, now| {
        allowed::<S>(db, &grant.id)?;
        let clock = Clock {
            zone: &given.zone,
            language,
            pace,
        };
        if S::Helpers::set_clock(db, &grant.id, &clock, now)? {
            Ok(())
        } else {
            Err(Error::Failure(INVALID))
        }
    })
    .await?;
    Ok(done())
}

fn has_press(made: &Made, rule: &str) -> bool {
    let whens = made.creation.rule(rule).map_or_default(|rule| rule.when.as_slice());
    whens.iter().any(|when| matches!(when, When::Press { .. }))
}

struct Tried {
    helper: Helper,
    outcome: Outcome,
    took_ms: i64,
}

fn tried<S: Services>(db: &Connection, opened: &Opened, id: &str, rule: &str) -> Result<Tried> {
    opened.check::<S>(db)?;
    let helper = opened.one::<S>(db, id)?;
    let made = Made::of::<S>(&helper)?;
    if !has_press(&made, rule) {
        return Err(Error::Failure(INVALID));
    }
    let started = Instant::now();
    let zone = zone::<S>(db, &helper.principal)?;
    let here = opened.here::<S>(db, &zone, zone.day_of(now()));
    let mut kept = S::Helpers::kept(db, id)?;
    if bare(&here.card(made.said(), &kept, Screen::Own)?)
        && let Some(due) = S::Helpers::next(db, id)?
    {
        let then = opened.here::<S>(db, &zone, due.day);
        ahead(&then, made.said(), &due.rule, &mut kept)?;
    }
    let because = Because::Press(Pressed::default());
    let outcome = here.outcome(made.said(), rule, &kept, because)?;
    Ok(Tried {
        helper,
        outcome,
        took_ms: i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX),
    })
}

pub(super) async fn press<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    id: String,
) -> Std<Response, Stop> {
    trust(api, &call.parts)?;
    let given: t::HelperPressed = call.json(SMALL, INVALID).await.map_err(again)?;
    if !is_uuid(&given.operation_id) {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    }
    let opened = opened(api, &call.parts, display).await?;
    let (opened, id) = api
        .db(move |store| {
            let tried = store.read(|db| tried::<S>(db, &opened, &id, &given.rule))?;
            let cause = Cause::Press {
                rule: given.rule,
                operation: given.operation_id,
            };
            let settle = Settle {
                helper: &id,
                principal: &tried.helper.principal,
                version: tried.helper.version,
                cause: &cause,
                outcome: tried.outcome,
                took_ms: tried.took_ms,
                now: now(),
                wrote: None,
            };
            store
                .write(|tx| shelving::settle::<S>(tx, settle))?
                .map_err(|refused| refusal(&refused))?;
            Ok((opened, id))
        })
        .await?;
    page_of(api, opened, id).await
}

pub(super) async fn undo<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
    run: String,
) -> Std<Response, Stop> {
    trust(api, parts)?;
    let opened = opened(api, parts, false).await?;
    let (opened, id) = api
        .db(move |store| {
            store.write(|tx| {
                opened.check::<S>(tx)?;
                let (reader, now) = (&opened.reader.grant.id, now());
                let undone = S::Helpers::undo(tx, reader, &id, &run, now)?.map_err(|refused| refusal(&refused))?;
                diary::take_back::<S>(tx, reader, &undone.entries, now)?;
                shelving::take_out::<S>(tx, reader, undone.shelved, now)
            })?;
            Ok((opened, id))
        })
        .await?;
    page_of(api, opened, id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_is_one_thing_at_a_time() {
        let nothing = t::HelperEdit {
            changes: None,
            from: None,
            to: None,
            back_to: None,
            on: None,
            on_tv: None,
            messages: None,
        };
        let off = t::HelperEdit {
            on: Some(false),
            ..nothing.clone()
        };
        let two = t::HelperEdit {
            on_tv: Some(true),
            ..off.clone()
        };
        let many = t::HelperEdit {
            messages: Some(4),
            ..nothing.clone()
        };
        let shown = t::HelperEdit {
            to: Some("0".repeat(64)),
            ..off.clone()
        };
        let kept = t::HelperEdit {
            changes: Some(Vec::new()),
            ..shown.clone()
        };
        let kept = t::HelperEdit { on: None, ..kept };
        assert_eq!(
            [&nothing, &off, &two, &many, &shown, &kept].map(single),
            [false, true, false, false, false, true]
        );
    }
}

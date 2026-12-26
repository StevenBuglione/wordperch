use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::http::header;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts_api::Common as _;
use wordperch_accounts_api::display::{Display as _, Turn};
use wordperch_contract::types::{DisplayAskFirst, DisplayTurn, DisplayTurnAnswer};
use wordperch_notify_api::push::{Message, Push as _};
use wordperch_reading_api::remote::Remote as _;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Call, Stop, no_content, ok, trusted, untrusted};
use super::super::display::{DISPLAY_COOKIE, kept};
use super::super::signed_in::{person, sent_origin, session_token};
use super::super::support::cookie;
use crate::Services;

pub(super) const PATIENCE: Duration = Duration::from_secs(6);
const BETWEEN_ALERTS: Duration = Duration::from_mins(1);

struct Asked {
    reader: String,
    until: Instant,
    refused: bool,
    alerted: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    Began { alert: bool },
    Goes,
    Refused,
}

#[derive(Default)]
pub(super) struct Asks(Mutex<HashMap<String, Asked>>);

impl Asks {
    fn with<T>(&self, work: impl FnOnce(&mut HashMap<String, Asked>) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn ask(&self, device: &str, reader: &str) -> Asking {
        let now = Instant::now();
        self.with(|all| {
            all.retain(|_, asked| asked.until > now || asked.alerted.elapsed() < BETWEEN_ALERTS);
            let Some(asked) = all.get_mut(device).filter(|asked| asked.reader == reader) else {
                let asked = Asked {
                    reader: reader.to_owned(),
                    until: now + PATIENCE,
                    refused: false,
                    alerted: now,
                };
                all.insert(device.to_owned(), asked);
                return Asking::Began { alert: true };
            };
            let going = asked.until > now;
            asked.until = now + PATIENCE;
            if std::mem::take(&mut asked.refused) {
                asked.until = now;
                return Asking::Refused;
            }
            if going {
                return Asking::Goes;
            }
            let alert = asked.alerted.elapsed() >= BETWEEN_ALERTS;
            if alert {
                asked.alerted = now;
            }
            Asking::Began { alert }
        })
    }

    pub(super) fn open(&self, device: &str, reader: &str) -> bool {
        self.with(|all| {
            all.get(device)
                .is_some_and(|asked| asked.reader == reader && !asked.refused && asked.until > Instant::now())
        })
    }

    fn refuse(&self, device: &str, reader: &str) {
        self.with(|all| {
            if let Some(asked) = all.get_mut(device).filter(|asked| asked.reader == reader) {
                asked.refused = true;
            }
        });
    }

    fn settle(&self, device: &str) {
        self.with(|all| all.remove(device));
    }
}

fn tv_token<S: Services>(api: &Api<S>, parts: &Parts) -> Result<String, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    cookie(&parts.headers, DISPLAY_COOKIE)
        .filter(|token| S::Accounts::token_shaped(token))
        .map(str::to_owned)
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))
}

fn secure(parts: &Parts) -> bool {
    parts
        .headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin.as_bytes().starts_with(b"https:"))
}

pub(super) async fn take<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = tv_token(api, parts)?;
    let held = token.clone();
    let turn = api
        .db(move |store| store.write(|tx| S::AccountsDisplay::take(tx, &held, now())))
        .await?;
    let asking = (!turn.open).then(|| api.live.asks.ask(&turn.id, &turn.principal));
    if let Some(Asking::Began { alert }) = asking {
        api.live.told(&turn.principal);
        if alert {
            alert_phones(api, &turn).await?;
        }
    }
    let mut reply = ok(&DisplayTurn {
        id: turn.id,
        name: turn.name,
        reader: turn.reader,
        reader_id: turn.principal,
        ask_first: turn.ask_first,
        open: turn.open,
        refused: asking == Some(Asking::Refused),
    });
    reply
        .headers_mut()
        .insert(header::SET_COOKIE, kept(api, &token, secure(parts)));
    Ok(reply)
}

async fn alert_phones<S: Services>(api: &Arc<Api<S>>, turn: &Turn) -> Result<(), Stop> {
    let reader = turn.principal.clone();
    let phones = api
        .db(move |store| store.read(|db| Ok(S::NotifyPush::elsewhere(db, &reader, &[0; 32])?)))
        .await?;
    let message = Message {
        id: format!("turn-{}", turn.id),
        kind: "inbox".to_owned(),
        title: format!("Is it you at {}?", turn.name),
        body: "Open WordPerch to say yes.".to_owned(),
        book: None,
        at: now(),
    };
    super::super::push::tell(api, phones, message);
    Ok(())
}

pub(super) async fn leave<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = tv_token(api, parts)?;
    let left = api
        .db(move |store| {
            store.write(|tx| {
                let left = S::AccountsDisplay::leave(tx, &token)?;
                if let Some((_, device)) = &left {
                    S::ReadingRemote::left(tx, device)?;
                }
                Ok(left)
            })
        })
        .await?;
    if let Some((reader, device)) = left {
        api.live.asks.settle(&device);
        api.live.ended(&reader, &device);
    }
    Ok(no_content())
}

fn showing<S: Services>(db: &Connection, reader: &str, device: &str, now: i64) -> wordperch_store::Result<bool> {
    if !S::ReadingRemote::is_uuid(device) {
        return Err(Error::Failure("display_not_found"));
    }
    Ok(S::ReadingRemote::now(db, reader, device, now)?.live)
}

pub(super) async fn answer<S: Services>(api: &Arc<Api<S>>, call: &mut Call, device: String) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let DisplayTurnAnswer { yes } = call.json(200, "invalid_display_request").await?;
    let server = Arc::clone(api);
    let asked = device.clone();
    let reader = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                if !server.live.asks.open(&asked, &grant.id) {
                    return Err(Error::Failure("display_not_found"));
                }
                if yes {
                    S::AccountsDisplay::answer(tx, &grant.id, &asked, now)?;
                }
                Ok(grant.id)
            })
        })
        .await?;
    if yes {
        api.live.asks.settle(&device);
    } else {
        api.live.asks.refuse(&device, &reader);
    }
    api.live.told(&reader);
    Ok(no_content())
}

pub(super) async fn ask_first<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    device: String,
) -> Result<Response, Stop> {
    sent_origin(api, &call.parts)?;
    let token = session_token::<S>(&call.parts)?;
    let DisplayAskFirst { on } = call.json(200, "invalid_display_request").await?;
    let reader = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                let grant = person::<S>(tx, &token, now)?;
                let showing = showing::<S>(tx, &grant.id, &device, now)?;
                S::AccountsDisplay::ask_first(tx, &grant.id, &device, on, showing, now)?;
                Ok(grant.id)
            })
        })
        .await?;
    api.live.told(&reader);
    Ok(no_content())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_ends_with_the_answer_or_when_the_tv_stops_asking() {
        let asks = Asks::default();
        assert!(!asks.open("tv", "sam"));
        assert_eq!(asks.ask("tv", "sam"), Asking::Began { alert: true });
        assert_eq!(asks.ask("tv", "sam"), Asking::Goes);
        assert!(asks.open("tv", "sam"));
        assert!(!asks.open("tv", "alex"));
        asks.refuse("tv", "alex");
        assert!(asks.open("tv", "sam"));
        asks.refuse("tv", "sam");
        assert!(!asks.open("tv", "sam"));
        assert_eq!(asks.ask("tv", "sam"), Asking::Refused);
        assert_eq!(asks.ask("tv", "sam"), Asking::Began { alert: false });
        asks.with(|all| all.get_mut("tv").unwrap().until = Instant::now());
        assert!(!asks.open("tv", "sam"));
        asks.settle("tv");
        assert_eq!(asks.ask("tv", "sam"), Asking::Began { alert: true });
    }
}

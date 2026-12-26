use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::response::Response;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use wordperch_contract::types::{VideoPart, VideoPlay, VideoPlayRequest};
use wordperch_store::Error;
use wordperch_video_api::{FilePlace, Format, Opened, Trailer, Trailers as _};

use super::{Watcher, installed, not_found, stopped};
use crate::Services;
use crate::api::Api;
use crate::api::access::Token;
use crate::api::account::{Call, Stop, early, ok, sent_from_here, token};
use crate::api::catalog::reader;
use crate::api::plugins::blocking;

const ENDS_AFTER: Duration = Duration::from_mins(2);
const MOST_SENT: usize = 16;
const MOST_EACH: usize = 4;
pub(super) const WHOLE: &str = "main";

#[derive(Clone)]
pub(super) struct Play {
    pub(super) token: Option<Token>,
    pub(super) display: bool,
    pub(super) watcher: Watcher,
    pub(super) trailer: Trailer,
    pub(super) format: Format,
}

struct Held {
    play: Arc<Play>,
    used: Instant,
    sending: usize,
}

type Tickets = Arc<Mutex<HashMap<String, Held>>>;

pub(super) struct Playing {
    tickets: Tickets,
    places: Arc<Semaphore>,
}

impl Default for Playing {
    fn default() -> Self {
        Self {
            tickets: Tickets::default(),
            places: Arc::new(Semaphore::new(MOST_SENT)),
        }
    }
}

impl std::fmt::Debug for Playing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Playing").finish_non_exhaustive()
    }
}

pub(super) struct Sending {
    pub(super) play: Arc<Play>,
    tickets: Tickets,
    ticket: String,
    _place: OwnedSemaphorePermit,
}

impl Sending {
    pub(super) fn end(&self) {
        let mut tickets = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        tickets.remove(&self.ticket);
    }
}

impl Drop for Sending {
    fn drop(&mut self) {
        let mut tickets = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(held) = tickets.get_mut(&self.ticket) {
            held.sending = held.sending.saturating_sub(1);
            held.used = Instant::now();
        }
    }
}

impl Playing {
    fn add(&self, ticket: String, play: Play) {
        let mut tickets = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        tickets.retain(|_, held| held.sending > 0 || held.used.elapsed() < ENDS_AFTER);
        let reader = &play.watcher.reader;
        let own = tickets.iter().filter(|(_, held)| held.play.watcher.reader == *reader);
        let mut own: Vec<(Instant, String)> = own.map(|(id, held)| (held.used, id.clone())).collect();
        own.sort_unstable();
        for (_, id) in own.iter().rev().skip(MOST_EACH - 1) {
            tickets.remove(id);
        }
        let held = Held {
            play: Arc::new(play),
            used: Instant::now(),
            sending: 0,
        };
        tickets.insert(ticket, held);
    }

    pub(super) fn send(&self, ticket: &str) -> Result<Sending, Stop> {
        let mut tickets = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        let held = tickets
            .get_mut(ticket)
            .filter(|held| held.sending > 0 || held.used.elapsed() < ENDS_AFTER)
            .ok_or_else(not_found)?;
        let place = Arc::clone(&self.places)
            .try_acquire_owned()
            .map_err(|_| Stop::Fail(Error::Failure("video_too_many_playing")))?;
        held.sending += 1;
        Ok(Sending {
            play: Arc::clone(&held.play),
            tickets: Arc::clone(&self.tickets),
            ticket: ticket.to_owned(),
            _place: place,
        })
    }
}

pub(super) async fn opened<S: Services>(
    api: &Arc<Api<S>>,
    watcher: &Watcher,
    source: &str,
    place: &FilePlace,
) -> Result<Opened, Stop> {
    let found = installed(api, Some(&watcher.reader)).await?;
    let found = found.into_iter().find(|found| found.id == source);
    let source = found.ok_or(Stop::Fail(Error::Failure("video_source_off")))?.source;
    let place = place.clone();
    blocking(move || Ok(source.open(&place)))
        .await?
        .map_err(|failure| stopped(&failure))
}

pub(super) async fn start<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    work: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let VideoPlayRequest { part } = call.json(1024, "invalid_screen_request").await?;
    let VideoPart::Trailer = part;
    let token = early(token(api, &call.parts, display).await)?;
    let reader = reader(api, token.clone(), display).await?;
    let watcher = Watcher::of(api, &reader, display).await?;
    let asked = watcher.clone();
    let trailer = api
        .db(move |store| store.read(|db| S::Video::trailer(db, asked.viewer(), &work)))
        .await?
        .ok_or_else(not_found)?;
    if let Err(stop) = opened(api, &watcher, &trailer.source, &trailer.file.place).await {
        api.screen.look.notify_one();
        return Err(stop);
    }
    let format = Format::of(&trailer.file.place.path).ok_or(Stop::Fail(Error::Failure("video_cannot_play")))?;
    let ticket = wordperch_crypto::tokens::secret_token().map_err(|error| Error::Random(error.to_string()))?;
    let answer = VideoPlay {
        address: format!("api/v2/play/{WHOLE}?ticket={ticket}"),
        media_type: format.content_type().to_owned(),
    };
    api.screen.playing.add(
        ticket,
        Play {
            token,
            display,
            watcher,
            trailer,
            format,
        },
    );
    Ok(ok(&answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(reader: &str) -> Play {
        Play {
            token: None,
            display: true,
            watcher: Watcher {
                reader: reader.to_owned(),
                sources: Vec::new(),
                ages: None,
            },
            trailer: Trailer {
                source: "files".to_owned(),
                item: "1".to_owned(),
                file: wordperch_video_api::File {
                    version: "file".to_owned(),
                    place: FilePlace {
                        folder: "1".to_owned(),
                        path: "a.mp4".to_owned(),
                        stamp: "1".to_owned(),
                    },
                },
            },
            format: Format::Mp4,
        }
    }

    #[test]
    fn a_ticket_ends_when_it_is_told_to_and_a_reader_holds_only_the_latest_few() {
        let playing = Playing::default();
        playing.add("other".to_owned(), play("bob"));
        for number in 0..=MOST_EACH {
            playing.add(number.to_string(), play("ann"));
        }
        assert!(playing.send("0").is_err());
        assert!(playing.send("1").is_ok() && playing.send("1").is_ok() && playing.send("other").is_ok());
        playing.send("1").ok().unwrap().end();
        assert!(playing.send("1").is_err());
    }

    #[test]
    fn only_so_many_are_sent_at_once() {
        let playing = Playing::default();
        playing.add("1".to_owned(), play("ann"));
        let sending: Vec<_> = (0..MOST_SENT).map(|_| playing.send("1").ok().unwrap()).collect();
        assert!(matches!(
            playing.send("1"),
            Err(Stop::Fail(Error::Failure("video_too_many_playing")))
        ));
        drop(sending);
        assert!(playing.send("1").is_ok());
    }
}

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use wordperch_accounts_api::devices::Devices as _;
use wordperch_accounts_api::display::Display as _;
use wordperch_contract::types::{VideoPart, VideoPlay, VideoPlayRequest, VideoReport};
use wordperch_store::{Error, now, uuid};
use wordperch_video_api::{
    Card, FilePlace, Films as _, Format, Mark, Opened, Report, Subtitles, Trailer, Trailers as _, Watching as _,
};

use super::{Watcher, index, installed, not_found, stopped, subtitles, wire};
use crate::Services;
use crate::api::Api;
use crate::api::access::Token;
use crate::api::account::{Call, Stop, early, no_content, ok, sent_from_here, token};
use crate::api::catalog::reader;
use crate::api::plugins::blocking;
use crate::api::reading::signed_in;

const ENDS_AFTER: Duration = Duration::from_mins(2);
const MOST_SENT: usize = 16;
const MOST_EACH: usize = 4;
const LONGEST_MS: u64 = 604_800_000;
const REPORT_EVERY_SECONDS: i64 = 10;
pub(super) const WHOLE: &str = "main";

#[derive(Clone)]
pub(super) struct Play {
    pub(super) id: String,
    pub(super) token: Option<Token>,
    pub(super) display: bool,
    pub(super) watcher: Watcher,
    pub(super) video: Trailer,
    pub(super) film: Option<String>,
    pub(super) format: Format,
    pub(super) duration_ms: Option<u64>,
    pub(super) subtitles: Vec<Subtitles>,
    pub(super) started_at: i64,
}

impl Play {
    fn is(&self, play: &str, reader: &str, display: bool) -> bool {
        self.id == play && self.watcher.reader == reader && self.display == display
    }
}

struct Held {
    play: Arc<Play>,
    used: Instant,
    sending: usize,
    at_ms: u64,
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
    fn moved(&self, play: &str, reader: &str, display: bool, at_ms: u64) -> Option<(Arc<Play>, bool)> {
        let mut tickets = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        let held = tickets.values_mut().find(|held| held.play.is(play, reader, display))?;
        held.used = Instant::now();
        let moved = held.at_ms != at_ms;
        held.at_ms = at_ms;
        Some((Arc::clone(&held.play), moved))
    }

    fn end(&self, play: &str, reader: &str, display: bool) {
        let mut tickets = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        tickets.retain(|_, held| !held.play.is(play, reader, display));
    }

    fn add(&self, ticket: String, play: Play, at_ms: u64) {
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
            at_ms,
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

#[derive(Debug)]
struct Found {
    video: Trailer,
    film: Option<String>,
    start_ms: u64,
    duration_ms: Option<u64>,
    marks: Vec<Mark>,
    subtitles: Vec<Subtitles>,
    next: Option<Card>,
}

async fn found<S: Services>(
    api: &Arc<Api<S>>,
    watcher: &Watcher,
    work: String,
    part: VideoPart,
) -> Result<Found, Stop> {
    let watcher = watcher.clone();
    let found = api.db(move |store| {
        store.read(|db| {
            let viewer = watcher.viewer();
            if part == VideoPart::Trailer {
                let trailer = S::Video::trailer(db, viewer, &work)?;
                return Ok(trailer.map(|video| Found {
                    video,
                    film: None,
                    start_ms: 0,
                    duration_ms: None,
                    marks: Vec::new(),
                    subtitles: Vec::new(),
                    next: None,
                }));
            }
            let Some(file) = S::Video::playable(db, viewer, &work)? else {
                return Ok(None);
            };
            let card = S::Video::card(db, viewer, &work)?;
            let place = card.and_then(|card| card.place).filter(|place| place.going);
            let subtitles = S::Video::subtitles(db, &file.source, &file.item, &file.file.version)?;
            Ok(Some(Found {
                subtitles,
                video: Trailer {
                    source: file.source,
                    item: file.item,
                    file: file.file,
                },
                start_ms: place.map_or(0, |place| place.at_ms),
                duration_ms: file.contents.duration_ms,
                marks: file.contents.marks,
                next: S::Video::after(db, viewer, &work)?,
                film: Some(work),
            }))
        })
    });
    found.await?.ok_or_else(not_found)
}

pub(super) async fn start<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    work: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let VideoPlayRequest { part } = call.json(1024, "invalid_screen_request").await?;
    let token = early(token(api, &call.parts, display).await)?;
    let reader = reader(api, token.clone(), display).await?;
    let watcher = Watcher::of(api, &reader, display).await?;
    let found = match found(api, &watcher, work, part).await {
        Ok(found) => found,
        Err(stop) => {
            index::missed(api, &watcher.sources).await;
            return Err(stop);
        }
    };
    let place = &found.video.file.place;
    if let Err(stop) = opened(api, &watcher, &found.video.source, place).await {
        index::missed(api, &watcher.sources).await;
        return Err(stop);
    }
    let format = Format::of(&place.path).ok_or(Stop::Fail(Error::Failure("video_cannot_play")))?;
    let ticket = wordperch_crypto::tokens::secret_token().map_err(|error| Error::Random(error.to_string()))?;
    let play = Play {
        id: uuid()?,
        token,
        display,
        watcher,
        video: found.video,
        film: found.film,
        format,
        duration_ms: found.duration_ms,
        subtitles: found.subtitles,
        started_at: now(),
    };
    let answer = VideoPlay {
        play: play.id.clone(),
        address: format!("api/v2/play/{WHOLE}?ticket={ticket}"),
        media_type: format.content_type().to_owned(),
        start_ms: wire::whole(found.start_ms),
        duration_ms: found.duration_ms.map(wire::whole),
        report_every_seconds: REPORT_EVERY_SECONDS,
        marks: wire::marks(found.marks),
        subtitles: subtitles::told(&play.subtitles, &ticket),
        next: found.next.map(wire::card),
    };
    api.screen.playing.add(ticket, play, found.start_ms);
    Ok(ok(&answer))
}

pub(super) async fn report<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    play: &str,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let asked: VideoReport = call.json(1024, "invalid_screen_request").await?;
    let millis = |value| u64::try_from(value).ok().filter(|value| *value <= LONGEST_MS);
    let at_ms = millis(asked.position_ms).ok_or_else(super::invalid)?;
    let told = asked.duration_ms.and_then(millis).filter(|length| *length > 0);
    let reader = signed_in(api, &call.parts, display, true).await?;
    let id = reader.grant.id;
    let playing = api.screen.playing.moved(play, &id, display, at_ms);
    let (play, moved) = playing.ok_or_else(not_found)?;
    let Some(work) = play.film.clone().filter(|_| moved) else {
        return Ok(no_content());
    };
    let (device, session) = (reader.device, reader.grant.digest);
    api.db(move |store| {
        store.write(|tx| {
            let device = named::<S>(tx, device.as_deref(), &session)?;
            let report = Report {
                play: &play.id,
                started_at: play.started_at,
                at_ms,
                duration_ms: told.or(play.duration_ms),
                device: device.as_deref(),
                now: now(),
            };
            S::Video::report(tx, &id, &work, &report)
        })
    })
    .await?;
    Ok(no_content())
}

pub(super) fn named<S: Services>(
    db: &Connection,
    device: Option<&str>,
    session: &[u8; 32],
) -> Result<Option<String>, Error> {
    match device {
        Some(device) => S::AccountsDisplay::device_name(db, device),
        None => S::AccountsDevices::name_of(db, session),
    }
}

pub(super) async fn end<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    play: &str,
) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let reader = signed_in(api, parts, display, true).await?;
    api.screen.playing.end(play, &reader.grant.id, display);
    Ok(no_content())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(reader: &str) -> Play {
        Play {
            id: format!("play-of-{reader}"),
            token: None,
            display: true,
            watcher: Watcher {
                reader: reader.to_owned(),
                sources: Vec::new(),
                ages: None,
                shared: true,
            },
            film: None,
            duration_ms: None,
            subtitles: Vec::new(),
            started_at: 0,
            video: Trailer {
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
        playing.add("other".to_owned(), play("bob"), 0);
        for number in 0..=MOST_EACH {
            playing.add(number.to_string(), play("ann"), 0);
        }
        assert!(playing.send("0").is_err());
        assert!(playing.send("1").is_ok() && playing.send("1").is_ok() && playing.send("other").is_ok());
        playing.send("1").ok().unwrap().end();
        assert!(playing.send("1").is_err());
    }

    #[test]
    fn only_a_place_that_moved_is_kept_and_only_for_who_plays_it() {
        let playing = Playing::default();
        playing.add("1".to_owned(), play("ann"), 0);
        let moved = |reader, display, at| {
            let found = playing.moved("play-of-ann", reader, display, at);
            found.map(|(_, moved)| moved)
        };
        assert_eq!(moved("ann", true, 0), Some(false), "paused where it began");
        assert_eq!(moved("ann", true, 10), Some(true));
        assert_eq!(moved("ann", true, 10), Some(false), "paused again");
        assert_eq!((moved("bob", true, 20), moved("ann", false, 20)), (None, None));
        playing.end("play-of-ann", "bob", true);
        assert!(playing.send("1").is_ok());
        playing.end("play-of-ann", "ann", true);
        assert!(playing.send("1").is_err());
    }

    #[test]
    fn only_so_many_are_sent_at_once() {
        let playing = Playing::default();
        playing.add("1".to_owned(), play("ann"), 0);
        let sending: Vec<_> = (0..MOST_SENT).map(|_| playing.send("1").ok().unwrap()).collect();
        assert!(matches!(
            playing.send("1"),
            Err(Stop::Fail(Error::Failure("video_too_many_playing")))
        ));
        drop(sending);
        assert!(playing.send("1").is_ok());
    }
}

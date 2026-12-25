use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{
    MusicAction, MusicCommand, MusicDestination, MusicDestinationChoice, MusicDestinations, MusicPlaying, MusicRepeat,
};
use wordperch_music_api::{
    Command, Control, Extra, Failure, LONGEST_ID, MOST_DESTINATIONS, Now, Place, Places as _, Plays, Repeat,
};
use wordperch_store::now;

use super::shelf::{invalid, shown};
use super::{Found, asked, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, trusted, untrusted};
use crate::api::support::error;

fn conflict(code: &'static str) -> Stop {
    Stop::Reply(error(StatusCode::CONFLICT, code))
}

fn gone() -> Stop {
    refused(&Failure::DestinationGone)
}

fn noted<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    reader: &str,
    source: &str,
    lost: bool,
) -> wordperch_store::Result<()> {
    if lost {
        S::Music::lost(tx, reader, source, now())
    } else {
        S::Music::used(tx, reader, source, now())
    }
}

pub(super) struct Player<'a, S: Services> {
    pub(super) api: &'a Arc<Api<S>>,
    pub(super) reader: &'a str,
    pub(super) found: &'a Found,
}

impl<S: Services> Player<'_, S> {
    fn has_places(&self) -> bool {
        self.found.can().has(Extra::Destinations)
    }

    pub(super) async fn place(&self) -> Result<Option<Place>, Stop> {
        if !self.has_places() {
            return Ok(None);
        }
        let (reader, source) = (self.reader.to_owned(), self.found.id.clone());
        let place = self
            .api
            .db(move |store| store.read(|db| S::Music::chosen(db, &reader, &source)));
        Ok(place.await?)
    }

    async fn note(&self, lost: bool) -> Result<(), Stop> {
        let (reader, source) = (self.reader.to_owned(), self.found.id.clone());
        let noted = self
            .api
            .db(move |store| store.write(|tx| noted::<S>(tx, &reader, &source, lost)));
        Ok(noted.await?)
    }

    pub(super) async fn plays_elsewhere(&self) -> Result<bool, Stop> {
        let can = self.found.can();
        Ok(can.plays.contains(&Plays::Controls) && (!can.streams() || self.place().await?.is_some()))
    }

    pub(super) async fn tell(&self, command: &Command) -> Result<(), Stop> {
        if !self.found.can().does(command.needs()) {
            return Err(refused(&Failure::NotSupported));
        }
        let place = self.place().await?;
        if self.has_places() && place.is_none() {
            return Err(conflict("music_destination_needed"));
        }
        let asks_again = matches!(command, Command::Play(_) | Command::Resume);
        if !asks_again && place.as_ref().is_some_and(|place| place.lost) {
            return Err(gone());
        }
        let at = place.as_ref().map(|place| place.id.as_str());
        match self.found.source.control(command, at).await {
            Ok(()) if place.is_some() => self.note(false).await,
            Ok(()) => Ok(()),
            Err(Failure::DestinationGone) => {
                self.note(true).await?;
                Err(gone())
            }
            Err(failure) => Err(refused(&failure)),
        }
    }

    pub(super) async fn hush(&self, place: Option<&Place>) -> Result<(), Failure> {
        let at = place.map(|place| place.id.as_str());
        match self.found.source.control(&Command::Pause, at).await {
            Err(Failure::DestinationGone) => Ok(()),
            told => told,
        }
    }

    pub(super) async fn now(&self) -> Result<Now, Stop> {
        if !self.found.can().does(Control::Play) {
            return Err(refused(&Failure::NotSupported));
        }
        let place = self.place().await?;
        if self.has_places() && place.is_none() {
            return Ok(Now::default());
        }
        let at = place.as_ref().map(|place| place.id.as_str());
        let mut playing = match self.found.source.now(at).await {
            Ok(playing) => playing,
            Err(Failure::DestinationGone) => {
                self.note(true).await?;
                return Err(gone());
            }
            Err(failure) => return Err(refused(&failure)),
        };
        if let Some(place) = place.as_ref().filter(|_| playing.playing) {
            if place.lost {
                self.hush(Some(place)).await.map_err(|failure| refused(&failure))?;
                playing.playing = false;
            } else {
                self.note(false).await?;
            }
        }
        Ok(playing)
    }

    async fn listed(&self) -> Result<Response, Stop> {
        if !self.has_places() {
            return Err(refused(&Failure::NotSupported));
        }
        let mut places = self
            .found
            .source
            .destinations()
            .await
            .map_err(|failure| refused(&failure))?;
        places.truncate(MOST_DESTINATIONS);
        let chosen = self.place().await?;
        let missing = chosen
            .as_ref()
            .is_some_and(|chosen| places.iter().all(|place| place.id != chosen.id));
        if missing {
            self.note(true).await?;
        }
        let (reader, source) = (self.reader.to_owned(), self.found.id.clone());
        let taken = self
            .api
            .db(move |store| store.read(|db| S::Music::taken(db, &reader, &source, now())))
            .await?;
        let destinations = places.into_iter().map(|place| MusicDestination {
            chosen: chosen.as_ref().is_some_and(|chosen| chosen.id == place.id),
            busy: taken.contains(&place.id),
            id: place.id,
            name: place.name,
        });
        Ok(ok(&MusicDestinations {
            destinations: destinations.collect(),
            lost: chosen.filter(|chosen| missing || chosen.lost).map(|chosen| chosen.name),
        }))
    }

    async fn forget(&self) -> Result<(), Stop> {
        let (reader, source) = (self.reader.to_owned(), self.found.id.clone());
        let left = self
            .api
            .db(move |store| store.write(|tx| S::Music::leave(tx, &reader, &source)));
        Ok(left.await?)
    }

    async fn go(&self, destination: &str) -> Result<(), Stop> {
        let places = self.found.source.destinations().await;
        let places = places.map_err(|failure| refused(&failure))?;
        let Some(wanted) = places.into_iter().find(|place| place.id == destination) else {
            return Err(Stop::Reply(error(StatusCode::NOT_FOUND, "music_destination_not_found")));
        };
        let before = self.place().await?;
        let (reader, source) = (self.reader.to_owned(), self.found.id.clone());
        let place = Place {
            id: wanted.id,
            name: wanted.name,
            lost: false,
        };
        let taken = self
            .api
            .db(move |store| store.write(|tx| S::Music::choose(tx, &reader, &source, &place, now())));
        if !taken.await? {
            return Err(conflict("music_destination_busy"));
        }
        if let Some(before) = before.filter(|before| before.id != destination)
            && let Err(failure) = self.hush(Some(&before)).await
        {
            tracing::info!(code = failure.code(), "the place used before could not be paused");
        }
        if let Err(failure) = self.found.source.choose(destination).await {
            self.forget().await?;
            return Err(refused(&failure));
        }
        Ok(())
    }

    async fn stop(&self) -> Result<(), Stop> {
        if let Some(place) = self.place().await? {
            self.hush(Some(&place)).await.map_err(|failure| refused(&failure))?;
            self.forget().await?;
        }
        Ok(())
    }
}

const fn repeat(repeat: MusicRepeat) -> Repeat {
    match repeat {
        MusicRepeat::Off => Repeat::Off,
        MusicRepeat::All => Repeat::All,
        MusicRepeat::One => Repeat::One,
    }
}

fn command_of(asked: MusicCommand) -> Option<Command> {
    Some(match asked.action {
        MusicAction::Play => match asked.item {
            Some(item) if item.is_empty() || item.len() > LONGEST_ID => return None,
            Some(item) => Command::Play(item),
            None => Command::Resume,
        },
        MusicAction::Pause => Command::Pause,
        MusicAction::Next => Command::Next,
        MusicAction::Previous => Command::Previous,
        MusicAction::Seek => Command::Seek(asked.seconds?),
        MusicAction::Volume => Command::Volume(asked.volume.filter(|volume| *volume <= 100)?),
        MusicAction::Repeat => Command::Repeat(repeat(asked.repeat?)),
        MusicAction::Shuffle => Command::Shuffle(asked.shuffle?),
    })
}

fn answered(now: Now) -> Response {
    ok(&MusicPlaying {
        playing: now.playing,
        item: now.item.map(|item| shown(item, None)),
        track: now.track.map(|track| shown(track, None)),
        position_seconds: now.position_seconds,
        volume: now.volume,
        repeat: now.repeat.map(|repeat| match repeat {
            Repeat::Off => MusicRepeat::Off,
            Repeat::All => MusicRepeat::All,
            Repeat::One => MusicRepeat::One,
        }),
        shuffle: now.shuffle,
    })
}

macro_rules! player {
    ($api:expr, $parts:expr, $display:expr, $source:expr => $player:ident, $does:expr) => {{
        let (reader, found) = asked($api, $parts, $display, $source).await?;
        let $player = Player {
            api: $api,
            reader: &reader,
            found: &found,
        };
        $does
    }};
}

pub(super) async fn playing<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
) -> Result<Response, Stop> {
    player!(api, parts, display, source => player, Ok(answered(player.now().await?)))
}

pub(super) async fn command<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    source: &str,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let command: MusicCommand = call.json(4096, "invalid_music_request").await?;
    let command = command_of(command).ok_or_else(invalid)?;
    player!(api, &call.parts, display, source => player, {
        player.tell(&command).await?;
        Ok(answered(player.now().await?))
    })
}

pub(super) async fn destinations<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
) -> Result<Response, Stop> {
    player!(api, parts, display, source => player, player.listed().await)
}

pub(super) async fn choose<S: Services>(api: &Arc<Api<S>>, call: &mut Call, source: &str) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let choice: MusicDestinationChoice = call.json(4096, "invalid_music_request").await?;
    player!(api, &call.parts, false, source => player, {
        if !player.has_places() {
            return Err(refused(&Failure::NotSupported));
        }
        player.go(&choice.destination).await?;
        player.listed().await
    })
}

pub(super) async fn leave<S: Services>(api: &Arc<Api<S>>, parts: &Parts, source: &str) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    player!(api, parts, false, source => player, {
        if !player.has_places() {
            return Err(refused(&Failure::NotSupported));
        }
        player.stop().await?;
        player.listed().await
    })
}

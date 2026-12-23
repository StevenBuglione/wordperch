use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_plugin::music::{Command, Item, MusicFailure, NowPlaying, RepeatMode};
use wordperch_plugin::service;

use crate::hub::{Playlist, accepted, asked, find, named};

#[derive(Deserialize)]
struct State {
    playing: bool,
    playlist: Option<Playlist>,
    position: Option<u32>,
    volume: Option<u32>,
    repeat: Option<String>,
    shuffle: Option<bool>,
}

fn path(speaker: Option<&str>) -> Result<String, MusicFailure> {
    match speaker {
        None => Ok("v1/player".to_owned()),
        Some(id) if named(id) => Ok(format!("v1/speakers/{id}")),
        Some(_) => Err(MusicFailure::DestinationGone),
    }
}

fn gone(speaker: Option<&str>, failure: MusicFailure) -> MusicFailure {
    if failure == MusicFailure::NotFound && speaker.is_some() {
        MusicFailure::DestinationGone
    } else {
        failure
    }
}

const fn mode(repeat: RepeatMode) -> &'static str {
    match repeat {
        RepeatMode::Off => "off",
        RepeatMode::All => "all",
        RepeatMode::One => "one",
    }
}

fn message(command: &Command) -> Result<Value, MusicFailure> {
    Ok(match command {
        Command::Play(id) => json!({"do": "play", "playlist": find(id)?.id}),
        Command::Resume => json!({"do": "resume"}),
        Command::Pause => json!({"do": "pause"}),
        Command::Next => json!({"do": "next"}),
        Command::Previous => json!({"do": "previous"}),
        Command::Seek(seconds) => json!({"do": "seek", "position": seconds}),
        Command::Volume(percent) => json!({"do": "volume", "volume": percent}),
        Command::Repeat(repeat) => json!({"do": "repeat", "repeat": mode(*repeat)}),
        Command::Shuffle(on) => json!({"do": "shuffle", "shuffle": on}),
    })
}

pub(crate) fn control(command: &Command, speaker: Option<&str>) -> Result<(), MusicFailure> {
    let path = path(speaker)?;
    accepted(service::post_json(&path, &message(command)?)?)
        .map(drop)
        .map_err(|failure| gone(speaker, failure))
}

pub(crate) fn now(speaker: Option<&str>) -> Result<NowPlaying, MusicFailure> {
    let state: State = asked(&path(speaker)?).map_err(|failure| gone(speaker, failure))?;
    Ok(NowPlaying {
        playing: state.playing,
        item: state.playlist.map(Item::from),
        track: None,
        position_seconds: state.position,
        volume: state.volume,
        repeat: match state.repeat.as_deref() {
            Some("off") => Some(RepeatMode::Off),
            Some("all") => Some(RepeatMode::All),
            Some("one") => Some(RepeatMode::One),
            _ => None,
        },
        shuffle: state.shuffle,
    })
}

pub(crate) fn choose(speaker: &str) -> Result<(), MusicFailure> {
    now(Some(speaker)).map(drop)
}

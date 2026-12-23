use wordperch_music_api::{
    Capabilities, Command, Control, Details, Extra, Failure, Format, Item, Kind, LONGEST_ID, List, Now, Plays, Repeat,
    View,
};

use crate::bindings::music::exports::wordperch::plugin::music as wit;
use crate::bindings::music::wordperch::plugin::music_types as types;
use crate::bindings::music_control::exports::wordperch::plugin::music_control as control;
use crate::bindings::music_metadata::exports::wordperch::plugin::music_metadata as metadata;
use crate::bindings::music_stream::exports::wordperch::plugin::music_stream as stream;
use crate::manifest::{MusicCapability, MusicControl, MusicList, MusicPlays, MusicSpec};

const LONGEST_TITLE: usize = 300;

pub(super) fn short(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn line(text: &str) -> Option<String> {
    let line = short(text.trim(), LONGEST_TITLE);
    (!line.is_empty()).then_some(line)
}

pub(super) fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= LONGEST_ID && !id.chars().any(char::is_control)
}

pub(super) fn told(failure: types::MusicFailure) -> Failure {
    match failure {
        types::MusicFailure::NotSignedIn => Failure::NotSignedIn,
        types::MusicFailure::NotFound => Failure::NotFound,
        types::MusicFailure::CannotPlay => Failure::CannotPlay,
        types::MusicFailure::NotSupported => Failure::NotSupported,
        types::MusicFailure::Busy(seconds) => Failure::Busy(seconds),
        types::MusicFailure::Unreachable => Failure::Unreachable,
        types::MusicFailure::DestinationGone => Failure::DestinationGone,
        types::MusicFailure::Failed(reason) => Failure::Failed(short(&reason, 200)),
    }
}

pub(super) const fn format(format: stream::AudioFormat) -> Format {
    match format {
        stream::AudioFormat::Mp3 => Format::Mp3,
        stream::AudioFormat::M4a => Format::M4a,
        stream::AudioFormat::Flac => Format::Flac,
        stream::AudioFormat::Wav => Format::Wav,
        stream::AudioFormat::Ogg => Format::Ogg,
        stream::AudioFormat::Opus => Format::Opus,
    }
}

pub(super) fn item(item: types::Item) -> Option<Item> {
    if !valid(&item.id) {
        return None;
    }
    Some(Item {
        id: item.id,
        kind: match item.kind {
            types::Kind::Album => Kind::Album,
            types::Kind::Playlist => Kind::Playlist,
            types::Kind::Track => Kind::Track,
        },
        title: line(&item.title)?,
    })
}

pub(super) fn details(found: Vec<metadata::Details>, asked: &[String]) -> Vec<Details> {
    let mut out: Vec<Details> = Vec::new();
    for one in found {
        if !asked.contains(&one.id) || out.iter().any(|other| other.id == one.id) {
            continue;
        }
        out.push(Details {
            id: one.id,
            artist: one.artist.as_deref().and_then(line),
            album: one.album.as_deref().and_then(line),
            track: one.track,
            disc: one.disc,
            seconds: one.seconds,
            year: one.year,
            genre: one.genre.as_deref().and_then(line),
        });
    }
    out
}

pub(super) fn view(view: &View) -> wit::View {
    match view {
        View::Albums => wit::View::Albums,
        View::Playlists => wit::View::Playlists,
        View::Tracks => wit::View::Tracks,
        View::Search(words) => wit::View::Search(words.clone()),
        View::Inside(id) => wit::View::Inside(id.clone()),
    }
}

pub(super) fn command(command: &Command) -> control::Command {
    match command {
        Command::Play(id) => control::Command::Play(id.clone()),
        Command::Resume => control::Command::Resume,
        Command::Pause => control::Command::Pause,
        Command::Next => control::Command::Next,
        Command::Previous => control::Command::Previous,
        Command::Seek(seconds) => control::Command::Seek(*seconds),
        Command::Volume(percent) => control::Command::Volume((*percent).min(100)),
        Command::Repeat(repeat) => control::Command::Repeat(match repeat {
            Repeat::Off => control::RepeatMode::Off,
            Repeat::All => control::RepeatMode::All,
            Repeat::One => control::RepeatMode::One,
        }),
        Command::Shuffle(on) => control::Command::Shuffle(*on),
    }
}

pub(super) fn now(now: control::NowPlaying, can: &Capabilities) -> Now {
    Now {
        playing: now.playing,
        item: now.item.and_then(item),
        track: now.track.and_then(item),
        position_seconds: now.position_seconds,
        volume: now
            .volume
            .filter(|_| can.does(Control::Volume))
            .map(|volume| volume.min(100)),
        repeat: now
            .repeat
            .filter(|_| can.does(Control::Repeat))
            .map(|repeat| match repeat {
                control::RepeatMode::Off => Repeat::Off,
                control::RepeatMode::All => Repeat::All,
                control::RepeatMode::One => Repeat::One,
            }),
        shuffle: now.shuffle.filter(|_| can.does(Control::Shuffle)),
    }
}

pub(super) fn capabilities(spec: &MusicSpec) -> Capabilities {
    Capabilities {
        plays: spec
            .plays
            .iter()
            .filter_map(|plays| match plays {
                MusicPlays::Streams => Some(Plays::Streams),
                MusicPlays::Controls => Some(Plays::Controls),
                MusicPlays::Unknown => None,
            })
            .collect(),
        lists: spec
            .lists
            .iter()
            .filter_map(|list| match list {
                MusicList::Albums => Some(List::Albums),
                MusicList::Playlists => Some(List::Playlists),
                MusicList::Tracks => Some(List::Tracks),
                MusicList::Unknown => None,
            })
            .collect(),
        searches: spec.searches,
        controls: spec
            .controls
            .iter()
            .filter_map(|control| match control {
                MusicControl::Play => Some(Control::Play),
                MusicControl::Pause => Some(Control::Pause),
                MusicControl::Next => Some(Control::Next),
                MusicControl::Previous => Some(Control::Previous),
                MusicControl::Seek => Some(Control::Seek),
                MusicControl::Volume => Some(Control::Volume),
                MusicControl::Repeat => Some(Control::Repeat),
                MusicControl::Shuffle => Some(Control::Shuffle),
                MusicControl::Unknown => None,
            })
            .collect(),
        extras: spec
            .capabilities
            .iter()
            .filter_map(|capability| match capability {
                MusicCapability::Artwork => Some(Extra::Artwork),
                MusicCapability::Metadata => Some(Extra::Metadata),
                MusicCapability::Destinations => Some(Extra::Destinations),
                MusicCapability::Unknown => None,
            })
            .collect(),
    }
}

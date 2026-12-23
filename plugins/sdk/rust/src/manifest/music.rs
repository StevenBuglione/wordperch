use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MusicPlays {
    Streams,
    Controls,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MusicList {
    Albums,
    Playlists,
    Tracks,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MusicCapability {
    Artwork,
    Metadata,
    Destinations,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MusicControl {
    Play,
    Pause,
    Next,
    Previous,
    Seek,
    Volume,
    Repeat,
    Shuffle,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicSpec {
    pub plays: Vec<MusicPlays>,
    pub lists: Vec<MusicList>,
    #[serde(default)]
    pub searches: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<MusicCapability>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<MusicControl>,
    #[serde(flatten)]
    pub later: BTreeMap<String, serde_json::Value>,
}

fn repeats<T: Ord + Copy>(values: &[T], unknown: T) -> bool {
    let mut sorted: Vec<T> = values.iter().copied().filter(|value| *value != unknown).collect();
    let named = sorted.len();
    sorted.sort_unstable();
    sorted.dedup();
    sorted.len() != named
}

impl MusicSpec {
    pub fn plays(&self, how: MusicPlays) -> bool {
        self.plays.contains(&how)
    }

    pub fn has(&self, capability: MusicCapability) -> bool {
        self.capabilities.contains(&capability)
    }

    pub fn interfaces(&self) -> Vec<&'static str> {
        let mut out = vec!["music"];
        for (needed, interface) in [
            (self.plays(MusicPlays::Streams), "music-stream"),
            (self.plays(MusicPlays::Controls), "music-control"),
            (self.has(MusicCapability::Artwork), "music-artwork"),
            (self.has(MusicCapability::Metadata), "music-metadata"),
            (self.has(MusicCapability::Destinations), "music-destinations"),
        ] {
            if needed {
                out.push(interface);
            }
        }
        out
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let controls = self.plays(MusicPlays::Controls);
        if !controls && !self.plays(MusicPlays::Streams) {
            out.push("music.plays must be STREAMS, CONTROLS or both".into());
        }
        if self.lists.iter().all(|list| *list == MusicList::Unknown) {
            out.push("music.lists must name what a reader can choose from: ALBUMS, PLAYLISTS or TRACKS".into());
        }
        if repeats(&self.plays, MusicPlays::Unknown)
            || repeats(&self.lists, MusicList::Unknown)
            || repeats(&self.capabilities, MusicCapability::Unknown)
            || repeats(&self.controls, MusicControl::Unknown)
        {
            out.push("music names something twice".into());
        }
        if controls && !(self.controls.contains(&MusicControl::Play) && self.controls.contains(&MusicControl::Pause)) {
            out.push("music that plays by CONTROLS needs at least PLAY and PAUSE in music.controls".into());
        }
        if !controls && !self.controls.is_empty() {
            out.push("music.controls is only for a plugin that plays by CONTROLS; the app controls a stream".into());
        }
        if !controls && self.has(MusicCapability::Destinations) {
            out.push("DESTINATIONS is only for a plugin that plays by CONTROLS".into());
        }
        out
    }

    pub fn unknown(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .later
            .keys()
            .map(|name| format!("music.{name} is not something this kit knows"))
            .collect();
        for (found, field) in [
            (self.plays.contains(&MusicPlays::Unknown), "plays"),
            (self.lists.contains(&MusicList::Unknown), "lists"),
            (self.capabilities.contains(&MusicCapability::Unknown), "capabilities"),
            (self.controls.contains(&MusicControl::Unknown), "controls"),
        ] {
            if found {
                out.push(format!("music.{field} names something this kit doesn't know"));
            }
        }
        out
    }
}

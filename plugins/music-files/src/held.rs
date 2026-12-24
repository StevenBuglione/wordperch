use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use wordperch_plugin::audio_files::{FileFormat, Tags};
use wordperch_plugin::records::{self, Change, Entry, Position};
use wordperch_plugin::sha256;

pub(crate) const FILES: &str = "files";
pub(crate) const WAITING: &str = "waiting";
pub(crate) const GONE: &str = "gone";
pub(crate) const ITEMS: &str = "items";
pub(crate) const INSIDE: &str = "inside";
pub(crate) const PLAYLISTS: &str = "playlists";
pub(crate) const PATHS: &str = "paths";
pub(crate) const TOUCHED: &str = "touched";

const PAGE: u32 = 500;
const ENOUGH: usize = 4_000;
const LONGEST_TITLE: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    New,
    Ready,
    Unreadable,
}

impl State {
    const fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Ready => "ready",
            Self::Unreadable => "unreadable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Song {
    format: String,
    pub(crate) title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) album_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) album_artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) disc: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) genre: Option<String>,
}

const FORMATS: [(FileFormat, &str); 6] = [
    (FileFormat::Mp3, "mp3"),
    (FileFormat::M4a, "m4a"),
    (FileFormat::Flac, "flac"),
    (FileFormat::Wav, "wav"),
    (FileFormat::Ogg, "ogg"),
    (FileFormat::Opus, "opus"),
];

fn short(text: &str) -> String {
    text.trim().chars().take(LONGEST_TITLE).collect()
}

pub(crate) fn name_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem).trim();
    short(if stem.is_empty() { name } else { stem })
}

fn album_id(folder: &str, path: &str, tags: &Tags) -> Option<String> {
    let title = tags.album.as_deref()?;
    let whose = tags.album_artist.as_deref().map_or_else(
        || format!("in {}", path.rsplit_once('/').map_or("", |(dir, _)| dir)),
        |artist| format!("by {}", artist.to_lowercase()),
    );
    Some(format!(
        "a-{}",
        digest(&format!("{folder}\0{whose}\0{}", title.to_lowercase()))
    ))
}

pub(crate) fn digest(text: &str) -> String {
    sha256::hex(text.as_bytes()).chars().take(32).collect()
}

impl Song {
    pub(crate) fn new(folder: &str, path: &str, tags: &Tags) -> Self {
        let title = tags.title.as_deref().map(short).filter(|title| !title.is_empty());
        let format = FORMATS.iter().find(|(format, _)| *format == tags.format);
        Self {
            format: format.map_or("mp3", |(_, name)| name).to_owned(),
            title: title.unwrap_or_else(|| name_of(path)),
            artist: tags.artist.clone(),
            album_id: album_id(folder, path, tags),
            album: tags.album.clone(),
            album_artist: tags.album_artist.clone(),
            disc: tags.disc,
            number: tags.number,
            seconds: tags.seconds,
            year: tags.year,
            genre: tags.genre.clone(),
        }
    }

    pub(crate) fn format(&self) -> Option<FileFormat> {
        FORMATS
            .iter()
            .find(|(_, name)| *name == self.format)
            .map(|(format, _)| *format)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub(crate) id: String,
    pub(crate) folder: String,
    pub(crate) path: String,
    pub(crate) state: State,
    pub(crate) stamp: String,
    song: String,
}

impl Held {
    pub(crate) fn new(id: String, folder: &str, path: &str, stamp: &str) -> Self {
        Self {
            id,
            folder: folder.to_owned(),
            path: path.to_owned(),
            state: State::New,
            stamp: stamp.to_owned(),
            song: String::new(),
        }
    }

    pub(crate) fn read(entry: Entry) -> Option<Self> {
        let (folder, path) = entry.order.split_once('/')?;
        let mut parts = entry.value.splitn(3, '\n');
        let state = parts.next()?;
        let state = [State::New, State::Ready, State::Unreadable]
            .into_iter()
            .find(|known| known.name() == state)?;
        Some(Self {
            folder: folder.to_owned(),
            path: path.to_owned(),
            state,
            stamp: parts.next()?.to_owned(),
            song: parts.next().unwrap_or_default().to_owned(),
            id: entry.id,
        })
    }

    pub(crate) fn entry(&self) -> Entry {
        self.at(format!("{}/{}", self.folder, self.path))
    }

    pub(crate) fn when_gone(&self) -> Entry {
        self.at(format!("{}{}", gone_as(&self.folder, &self.stamp), self.id))
    }

    fn at(&self, order: String) -> Entry {
        Entry {
            id: self.id.clone(),
            order,
            words: String::new(),
            value: format!("{}\n{}\n{}", self.state.name(), self.stamp, self.song),
        }
    }

    pub(crate) fn is_playlist(&self) -> bool {
        self.id.starts_with("p-")
    }

    pub(crate) fn song(&self) -> Option<Song> {
        serde_json::from_str(&self.song).ok()
    }

    pub(crate) fn became(&mut self, state: State, stamp: &str, song: Option<&Song>) {
        self.state = state;
        stamp.clone_into(&mut self.stamp);
        self.song = song
            .and_then(|song| serde_json::to_string(song).ok())
            .unwrap_or_default();
    }
}

pub(crate) fn gone_as(folder: &str, stamp: &str) -> String {
    let before_moving = stamp.split_once('/').map_or(stamp, |(same, _)| same);
    format!("{folder}/{before_moving}/")
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Shown {
    pub(crate) title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) genre: Option<String>,
}

pub(crate) fn item(id: &str, shown: &Shown, words: &[Option<&str>]) -> Change {
    let words: Vec<String> = words.iter().flatten().map(|words| words.to_lowercase()).collect();
    let kind = id.split_once('-').map_or("t", |(kind, _)| kind);
    let entry = Entry {
        id: id.to_owned(),
        order: format!("{kind}/{}", shown.title.to_lowercase()),
        words: words.join(" "),
        value: serde_json::to_string(shown).unwrap_or_default(),
    };
    records::put(ITEMS, entry)
}

pub(crate) fn inside(container: &str, place: &str, track: &str) -> Change {
    let entry = Entry {
        id: format!("{container}/{track}"),
        order: format!("{container}/{place}"),
        words: String::new(),
        value: track.to_owned(),
    };
    records::put(INSIDE, entry)
}

#[derive(Debug)]
pub(crate) struct Pages {
    list: &'static str,
    prefix: String,
    after: Option<Position>,
    page: std::vec::IntoIter<Entry>,
    ended: bool,
}

pub(crate) fn every(list: &'static str, prefix: &str) -> Pages {
    Pages {
        list,
        prefix: prefix.to_owned(),
        after: None,
        page: Vec::new().into_iter(),
        ended: false,
    }
}

impl Iterator for Pages {
    type Item = Entry;

    fn next(&mut self) -> Option<Entry> {
        if self.page.len() == 0 && !self.ended {
            let page = records::page(self.list, &self.prefix, self.after.as_ref(), PAGE);
            self.ended = page.len() < usize::try_from(PAGE).unwrap_or(usize::MAX);
            self.after = page.last().map(Entry::position);
            self.page = page.into_iter();
        }
        self.page.next()
    }
}

pub(crate) fn any(list: &str, prefix: &str) -> Option<Entry> {
    records::page(list, prefix, None, 1).pop()
}

pub(crate) fn held(ids: &[String]) -> BTreeMap<String, Held> {
    let found = ids.chunks(records::MOST_IDS).flat_map(|ids| records::get(FILES, ids));
    found
        .filter_map(Held::read)
        .map(|held| (held.id.clone(), held))
        .collect()
}

pub(crate) fn at(folder: &str, path: &str) -> Option<Held> {
    let order = format!("{folder}/{path}");
    any(FILES, &order)
        .filter(|entry| entry.order == order)
        .and_then(Held::read)
}

#[derive(Debug, Default)]
pub(crate) struct Changes {
    waiting: Vec<Change>,
    touched: BTreeSet<String>,
}

impl Changes {
    pub(crate) fn add(&mut self, changes: impl IntoIterator<Item = Change>) -> Result<(), String> {
        let touched = &mut self.touched;
        self.waiting.extend(changes.into_iter().filter(|change| match change {
            Change::Put((list, entry)) if list == TOUCHED => touched.insert(entry.id.clone()),
            Change::Put(_) | Change::Delete(_) | Change::Clear(_) => true,
        }));
        if self.waiting.len() >= ENOUGH {
            self.write()
        } else {
            Ok(())
        }
    }

    pub(crate) fn write(&mut self) -> Result<(), String> {
        self.touched.clear();
        for some in std::mem::take(&mut self.waiting).chunks(records::MOST_CHANGES) {
            records::write(some)?;
        }
        Ok(())
    }
}

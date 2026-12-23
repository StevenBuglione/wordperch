use serde::Deserialize;
use wordperch_plugin::media::{self, Media};
use wordperch_plugin::music::{AudioFormat, AudioInfo, Item, Kind, MusicFailure, Page, Track, View};
use wordperch_plugin::service::{self, Incoming};

const LONGEST_LIST: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Listed {
    items: Vec<Entry>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    title: String,
}

pub(crate) struct Song {
    info: AudioInfo,
    media: Media,
}

impl Track for Song {
    fn info(&self) -> AudioInfo {
        self.info.clone()
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, MusicFailure> {
        Ok(self.media.read()?)
    }
}

pub(crate) fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.extend(
                [byte >> 4, byte & 15]
                    .into_iter()
                    .filter_map(|half| char::from_digit(u32::from(half), 16)),
            );
        }
        out
    })
}

fn kind(id: &str) -> Result<Kind, MusicFailure> {
    let (shelf, name) = id.split_once('/').ok_or(MusicFailure::NotFound)?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(MusicFailure::NotFound);
    }
    match shelf {
        "albums" => Ok(Kind::Album),
        "playlists" => Ok(Kind::Playlist),
        "tracks" => Ok(Kind::Track),
        _ => Err(MusicFailure::NotFound),
    }
}

impl Entry {
    fn item(self) -> Option<Item> {
        Some(Item {
            kind: kind(&self.path).ok()?,
            id: self.path,
            title: self.title,
        })
    }
}

fn accepted(status: u16, retry_after: Option<u32>) -> Result<(), MusicFailure> {
    match MusicFailure::from_status(status, retry_after) {
        None => Ok(()),
        Some(MusicFailure::Failed(_)) => Err(MusicFailure::Failed(format!(
            "The music server answered with status {status}."
        ))),
        Some(failure) => Err(failure),
    }
}

fn asked(path: &str) -> Result<Incoming, MusicFailure> {
    let incoming = service::get(path)?;
    let answer = incoming.answer();
    accepted(answer.status, answer.retry_after)?;
    Ok(incoming)
}

pub(crate) fn browse(view: &View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
    let (path, words) = match view {
        View::Albums => ("v1/albums".to_owned(), String::new()),
        View::Playlists => ("v1/playlists".to_owned(), String::new()),
        View::Tracks => ("v1/tracks".to_owned(), String::new()),
        View::Search(words) => ("v1/search".to_owned(), format!("&words={}", encoded(words))),
        View::Inside(id) => {
            kind(id)?;
            (format!("v1/{id}/tracks"), String::new())
        }
    };
    let after = cursor.map_or_else(String::new, |cursor| format!("&after={}", encoded(cursor)));
    let listed: Listed = asked(&format!("{path}?limit={limit}{words}{after}"))?.json(LONGEST_LIST)?;
    Ok(Page {
        items: listed.items.into_iter().filter_map(Entry::item).collect(),
        next: listed.next,
    })
}

pub(crate) fn find(id: &str) -> Result<Item, MusicFailure> {
    kind(id)?;
    let entry: Entry = asked(&format!("v1/{id}"))?.json(LONGEST_LIST)?;
    entry.item().ok_or(MusicFailure::NotFound)
}

pub(crate) fn open(track: &str, offset: u64) -> Result<Song, MusicFailure> {
    if kind(track)? != Kind::Track {
        return Err(MusicFailure::CannotPlay);
    }
    let media = media::open(&format!("v1/{track}/audio"), offset)?;
    let answer = media.answer();
    accepted(answer.status, answer.retry_after)?;
    let length = media
        .length()
        .ok_or_else(|| MusicFailure::Failed("The music server didn't say how long the song is.".to_owned()))?;
    let format = answer.content_type.as_deref().and_then(AudioFormat::from_content_type);
    let info = AudioInfo {
        format: format.ok_or(MusicFailure::CannotPlay)?,
        length,
        version: None,
    };
    Ok(Song { info, media })
}

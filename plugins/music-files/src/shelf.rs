use std::collections::BTreeMap;

use wordperch_plugin::music::{Details, Item, Kind, MusicFailure, Page, View};
use wordperch_plugin::records::{self, Entry, Position};

use crate::held::{self, INSIDE, ITEMS, Shown, TOUCHED, WAITING};

const LONGEST_ID: usize = 200;
const TRY_AGAIN_SECONDS: u32 = 5;

fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= LONGEST_ID
}

fn kind(id: &str) -> Option<Kind> {
    match id.split_once('-')?.0 {
        "a" => Some(Kind::Album),
        "p" => Some(Kind::Playlist),
        "t" => Some(Kind::Track),
        _ => None,
    }
}

fn shown(entry: &Entry) -> Option<Shown> {
    serde_json::from_str(&entry.value).ok()
}

fn as_item(entry: &Entry) -> Option<Item> {
    Some(Item {
        id: entry.id.clone(),
        kind: kind(&entry.id)?,
        title: shown(entry)?.title,
    })
}

fn one(list: &str, id: &str) -> Option<Entry> {
    valid(id).then(|| records::get(list, &[id.to_owned()]).pop()).flatten()
}

pub(crate) fn missing() -> MusicFailure {
    if held::any(WAITING, "").is_some() || held::any(TOUCHED, "").is_some() {
        MusicFailure::Busy(Some(TRY_AGAIN_SECONDS))
    } else {
        MusicFailure::NotFound
    }
}

pub(crate) fn find(id: &str) -> Result<Item, MusicFailure> {
    if kind(id).is_none() {
        return Err(MusicFailure::NotFound);
    }
    one(ITEMS, id).as_ref().and_then(as_item).ok_or_else(missing)
}

fn after(list: &str, cursor: Option<&str>) -> Result<Option<Position>, MusicFailure> {
    let Some(cursor) = cursor else { return Ok(None) };
    let entry = one(list, cursor).ok_or(MusicFailure::NotFound)?;
    Ok(Some(entry.position()))
}

fn split(mut entries: Vec<Entry>, limit: u32) -> (Vec<Entry>, Option<String>) {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let more = entries.len() > limit;
    entries.truncate(limit);
    let next = entries.last().map(|entry| entry.id.clone()).filter(|_| more);
    (entries, next)
}

fn listed(prefix: &str, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
    let after = after(ITEMS, cursor)?;
    let (entries, next) = split(records::page(ITEMS, prefix, after.as_ref(), limit + 1), limit);
    Ok(Page {
        items: entries.iter().filter_map(as_item).collect(),
        next,
    })
}

fn found(words: &str, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
    let skip: u32 = cursor.map_or(Ok(0), str::parse).map_err(|_| MusicFailure::NotFound)?;
    let (entries, more) = split(records::search(ITEMS, words, skip, limit + 1), limit);
    Ok(Page {
        items: entries.iter().filter_map(as_item).collect(),
        next: more.map(|_| skip.saturating_add(limit).to_string()),
    })
}

fn inside(id: &str, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
    if find(id)?.kind == Kind::Track {
        return Err(MusicFailure::NotFound);
    }
    let after = after(INSIDE, cursor)?;
    let entries = records::page(INSIDE, &format!("{id}/"), after.as_ref(), limit + 1);
    let (entries, next) = split(entries, limit);
    let ids: Vec<String> = entries.into_iter().map(|entry| entry.value).collect();
    let known = records::get(ITEMS, &ids);
    let known: BTreeMap<&str, &Entry> = known.iter().map(|entry| (entry.id.as_str(), entry)).collect();
    let items = ids.iter().filter_map(|id| known.get(id.as_str()).copied());
    Ok(Page {
        items: items.filter_map(as_item).collect(),
        next,
    })
}

pub(crate) fn browse(view: &View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
    match view {
        View::Albums => listed("a/", cursor, limit),
        View::Playlists => listed("p/", cursor, limit),
        View::Tracks => listed("t/", cursor, limit),
        View::Search(words) => found(words, cursor, limit),
        View::Inside(id) => inside(id, cursor, limit),
    }
}

fn of_tracks(ids: &[String]) -> Vec<Details> {
    let known = held::held(ids);
    let songs = known.into_iter().filter_map(|(id, held)| Some((id, held.song()?)));
    let details = songs.map(|(id, song)| Details {
        id,
        artist: song.artist,
        album: song.album,
        track: song.number,
        disc: song.disc,
        seconds: song.seconds,
        year: song.year,
        genre: song.genre,
    });
    details.collect()
}

pub(crate) fn describe(ids: &[String]) -> Vec<Details> {
    let ids = ids.iter().filter(|id| valid(id)).cloned();
    let (tracks, containers): (Vec<String>, Vec<String>) = ids.partition(|id| kind(id) == Some(Kind::Track));
    let mut details = of_tracks(&tracks);
    let containers = records::get(ITEMS, &containers);
    details.extend(containers.iter().filter_map(|entry| {
        let shown = shown(entry)?;
        Some(Details {
            id: entry.id.clone(),
            artist: shown.artist,
            album: None,
            track: None,
            disc: None,
            seconds: shown.seconds,
            year: shown.year,
            genre: shown.genre,
        })
    }));
    details
}

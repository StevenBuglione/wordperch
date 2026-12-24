use std::collections::BTreeSet;

use wordperch_plugin::clock;
use wordperch_plugin::records::{self, Change, Entry};

use crate::held::{
    self, Changes, INSIDE, ITEMS, PATHS, PLAYLISTS, Shown, Song, State, TOUCHED, every, held, inside, item,
};

const TOGETHER: usize = 500;

pub(crate) fn touch(container: &str) -> Change {
    let entry = Entry {
        id: container.to_owned(),
        order: container.to_owned(),
        words: String::new(),
        value: String::new(),
    };
    records::put(TOUCHED, entry)
}

pub(crate) fn touch_playlists() -> Result<(), String> {
    let mut changes = Changes::default();
    for playlist in every(PLAYLISTS, "") {
        changes.add([touch(&playlist.id)])?;
    }
    changes.write()
}

#[derive(Default)]
struct Summary {
    songs: usize,
    title: Option<String>,
    album_artist: Option<String>,
    artists: BTreeSet<String>,
    genres: BTreeSet<String>,
    seconds: Option<u32>,
    year: Option<u32>,
}

fn first(kept: &mut Option<String>, found: Option<String>) {
    if let Some(found) = found
        && kept.as_ref().is_none_or(|kept| found < *kept)
    {
        *kept = Some(found);
    }
}

fn only(found: BTreeSet<String>) -> Option<String> {
    let mut found = found.into_iter();
    found.next().filter(|_| found.next().is_none())
}

fn some_of(found: &mut BTreeSet<String>, one: Option<String>) {
    if found.len() < 2 {
        found.extend(one);
    }
}

impl Summary {
    fn add(&mut self, song: Song) {
        self.songs += 1;
        first(&mut self.title, song.album);
        first(&mut self.album_artist, song.album_artist);
        some_of(&mut self.artists, song.artist);
        some_of(&mut self.genres, song.genre);
        if let Some(seconds) = song.seconds {
            self.seconds = Some(self.seconds.unwrap_or_default().saturating_add(seconds));
        }
        self.year = self.year.into_iter().chain(song.year).min();
    }
}

fn album(id: &str) -> Change {
    let mut whole = Summary::default();
    let mut tracks = every(INSIDE, &format!("{id}/")).map(|entry| entry.value);
    loop {
        let some: Vec<String> = tracks.by_ref().take(TOGETHER).collect();
        if some.is_empty() {
            break;
        }
        held(&some)
            .values()
            .filter_map(held::Held::song)
            .for_each(|song| whole.add(song));
    }
    if whole.songs == 0 {
        return records::delete(ITEMS, id);
    }
    let shown = Shown {
        title: whole.title.unwrap_or_default(),
        artist: whole.album_artist.or_else(|| only(whole.artists)),
        seconds: whole.seconds,
        year: whole.year,
        genre: only(whole.genres),
    };
    item(id, &shown, &[Some(&shown.title), shown.artist.as_deref()])
}

fn playlist(id: &str) -> Result<Change, String> {
    let own = format!("{id}/");
    let mut changes = Changes::default();
    changes.add([records::clear(INSIDE, &own)])?;
    let known = records::get(PLAYLISTS, &[id.to_owned()]).pop();
    let Some((folder, title)) = known.and_then(|entry| Some((entry.order.split_once('/')?.0.to_owned(), entry.value)))
    else {
        changes.write()?;
        return Ok(records::delete(ITEMS, id));
    };
    let mut whole = Summary::default();
    for path in every(PATHS, &own) {
        let track = held::at(&folder, &path.value).filter(|held| held.state == State::Ready);
        let Some((track, song)) = track.and_then(|held| held.song().map(|song| (held.id, song))) else {
            continue;
        };
        let place = path.order.strip_prefix(&own).unwrap_or_default();
        changes.add([inside(id, place, &track)])?;
        whole.add(song);
    }
    changes.write()?;
    if whole.songs == 0 {
        return Ok(records::delete(ITEMS, id));
    }
    let shown = Shown {
        title,
        artist: only(whole.artists),
        seconds: whole.seconds,
        ..Shown::default()
    };
    Ok(item(id, &shown, &[Some(&shown.title)]))
}

pub(crate) fn settle(until: i64) -> Result<(), String> {
    let mut changes = Changes::default();
    for touched in every(TOUCHED, "") {
        if clock::now_seconds() >= until {
            break;
        }
        let id = &touched.id;
        let summed = if id.starts_with("p-") { playlist(id)? } else { album(id) };
        changes.add([summed, records::delete(TOUCHED, id)])?;
    }
    changes.write()
}

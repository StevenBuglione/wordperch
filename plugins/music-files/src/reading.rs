use wordperch_plugin::audio_files::{self, AudioFile, MOST_AT_ONCE};
use wordperch_plugin::clock;
use wordperch_plugin::folders::{self, FolderFailure};
use wordperch_plugin::records::{self, Change, Entry};

use crate::containers;
use crate::held::{self, Changes, FILES, Held, PATHS, PLAYLISTS, Shown, Song, State, WAITING, inside, item, name_of};
use crate::look::{Looking, Status, Stopped};
use crate::playlist::{self, LARGEST, Playlist};
use crate::walking::{gone, off_the_shelf};

const KEPT_TOGETHER: u32 = 512;

fn listed(id: &str, song: &Song) -> Vec<Change> {
    let words = [Some(song.title.as_str()), song.artist.as_deref(), song.album.as_deref()];
    let shown = Shown {
        title: song.title.clone(),
        ..Shown::default()
    };
    let mut changes = vec![item(id, &shown, &words)];
    if let Some(album) = &song.album_id {
        let (disc, number) = (song.disc.unwrap_or_default(), song.number.unwrap_or_default());
        let place = format!("{disc:010}/{number:010}/{}", song.title.to_lowercase());
        changes.extend([inside(album, &place, id), containers::touch(album)]);
    }
    changes
}

const fn count(status: &mut Status, state: State) -> Option<&mut u32> {
    match state {
        State::Ready => Some(&mut status.ready),
        State::Unreadable => Some(&mut status.unreadable),
        State::New => None,
    }
}

fn track(mut held: Held, file: Option<AudioFile>, status: &mut Status) -> Vec<Change> {
    if let Some(before) = count(status, held.state) {
        *before = before.saturating_sub(1);
    }
    let Some(file) = file else {
        return gone(&held);
    };
    let mut changes = match held.state {
        State::New => Vec::new(),
        State::Ready | State::Unreadable => off_the_shelf(&held),
    };
    let song = file.tags.map(|tags| Song::new(&held.folder, &held.path, &tags));
    let state = if song.is_some() {
        State::Ready
    } else {
        State::Unreadable
    };
    if let Some(now) = count(status, state) {
        *now += 1;
    }
    held.became(state, &file.stamp, song.as_ref());
    changes.push(records::put(FILES, held.entry()));
    changes.push(records::delete(WAITING, &held.id));
    changes.extend(song.iter().flat_map(|song| listed(&held.id, song)));
    changes
}

fn contents(held: &Held) -> Result<Option<(String, Playlist)>, FolderFailure> {
    let read = || {
        let now = folders::stat(&held.folder, &held.path)?;
        let bytes = folders::open(&held.folder, &held.path, &now.stamp, 0)?.all(LARGEST)?;
        Ok((now.stamp, playlist::read(&held.path, bytes)))
    };
    match read() {
        Ok(read) => Ok(Some(read)),
        Err(FolderFailure::NotFound) => Ok(None),
        Err(FolderFailure::Changed | FolderFailure::Refused(_)) => Ok(Some((held.stamp.clone(), Playlist::default()))),
        Err(failure) => Err(failure),
    }
}

fn playlist(mut held: Held) -> Result<Vec<Change>, Stopped> {
    let Some((stamp, read)) = contents(&held)? else {
        return Ok(gone(&held));
    };
    let mut paths = Changes::default();
    paths.add([records::clear(PATHS, &format!("{}/", held.id))])?;
    for (place, path) in read.paths.into_iter().enumerate() {
        let place = format!("{}/{place:05}", held.id);
        let entry = Entry {
            id: place.clone(),
            order: place,
            words: String::new(),
            value: path,
        };
        paths.add([records::put(PATHS, entry)])?;
    }
    paths.write()?;
    held.became(State::Ready, &stamp, None);
    let named = Entry {
        value: read.title.unwrap_or_else(|| name_of(&held.path)),
        ..held.entry()
    };
    Ok(vec![
        records::put(FILES, held.entry()),
        records::put(PLAYLISTS, named),
        records::delete(WAITING, &held.id),
    ])
}

fn group(looking: &mut Looking, ids: &[String], changes: &mut Changes) -> Result<(), Stopped> {
    let mut known = held::held(ids);
    let mut tracks = Vec::new();
    for id in ids {
        match known.remove(id) {
            None => changes.add([records::delete(WAITING, id)])?,
            Some(held) if held.is_playlist() => changes.add(playlist(held)?)?,
            Some(held) => tracks.push(held),
        }
    }
    let paths: Vec<String> = tracks.iter().map(|held| held.path.clone()).collect();
    let read = if paths.is_empty() {
        Vec::new()
    } else {
        audio_files::describe(&looking.id, &paths)?
    };
    for (held, file) in tracks.into_iter().zip(read) {
        changes.add(track(held, file, &mut looking.status))?;
    }
    let done = u32::try_from(ids.len()).unwrap_or(u32::MAX);
    looking.status.waiting = looking.status.waiting.saturating_sub(done);
    Ok(())
}

pub(crate) fn some(looking: &mut Looking, until: i64) -> Result<bool, Stopped> {
    let waiting = records::page(WAITING, &format!("{}/", looking.id), None, KEPT_TOGETHER);
    let ids: Vec<String> = waiting.into_iter().map(|entry| entry.id).collect();
    let mut changes = Changes::default();
    let mut read = Ok(());
    for ids in ids.chunks(MOST_AT_ONCE) {
        read = group(looking, ids, &mut changes);
        if read.is_err() || clock::now_seconds() >= until {
            break;
        }
    }
    changes.write()?;
    read.map(|()| !ids.is_empty())
}

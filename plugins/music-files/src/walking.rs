use std::cmp::Ordering;

use wordperch_plugin::folders::{self, Entry as File, FolderFailure, Problem, Walk};
use wordperch_plugin::records::{self, Change, Entry};

use crate::containers;
use crate::held::{
    self, Changes, FILES, GONE, Held, INSIDE, ITEMS, PATHS, PLAYLISTS, Pages, State, WAITING, digest, gone_as,
};
use crate::look::{Status, Stopped};

const SONGS: [&str; 7] = ["mp3", "m4a", "flac", "wav", "ogg", "oga", "opus"];
const LISTS: [&str; 2] = ["m3u", "m3u8"];
const MOST_TRACKS: u32 = 100_000;
const MOST_PLAYLISTS: u32 = 5_000;
const MOST_GONE: usize = 10_000;

fn is_playlist(path: &str) -> bool {
    let ending = path.rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|ending| LISTS.iter().any(|list| list.eq_ignore_ascii_case(ending)))
}

pub(crate) fn waits(held: &Held, how: &str) -> Change {
    let entry = Entry {
        value: format!("{how}\n{}", held.stamp),
        ..held.entry()
    };
    records::put(WAITING, entry)
}

pub(crate) fn off_the_shelf(held: &Held) -> Vec<Change> {
    let mut changes = vec![records::delete(ITEMS, &held.id)];
    if let Some(album) = held.song().and_then(|song| song.album_id) {
        changes.push(records::delete(INSIDE, &format!("{album}/{}", held.id)));
        changes.push(containers::touch(&album));
    }
    changes
}

pub(crate) fn without(held: &Held) -> Vec<Change> {
    let mut changes = off_the_shelf(held);
    changes.extend([records::delete(FILES, &held.id), records::delete(WAITING, &held.id)]);
    if held.is_playlist() {
        let own = format!("{}/", held.id);
        changes.extend([
            records::delete(PLAYLISTS, &held.id),
            records::clear(PATHS, &own),
            records::clear(INSIDE, &own),
        ]);
    }
    changes
}

pub(crate) fn gone(held: &Held) -> Vec<Change> {
    let mut changes = without(held);
    if !held.is_playlist() {
        changes.push(records::put(GONE, held.when_gone()));
    }
    changes
}

fn added(folder: &str, file: &File) -> [Change; 2] {
    let kind = if is_playlist(&file.path) { "p" } else { "t" };
    let id = format!("{kind}-{}", digest(&format!("{folder}\0{}\0{}", file.path, file.stamp)));
    let held = Held::new(id, folder, &file.path, &file.stamp);
    [records::put(FILES, held.entry()), waits(&held, "new")]
}

struct Files {
    walk: Walk,
    page: std::vec::IntoIter<File>,
    ended: bool,
}

impl Files {
    fn next(&mut self) -> Result<Option<File>, FolderFailure> {
        if self.page.len() == 0 && !self.ended {
            let page = self.walk.next_files()?;
            self.ended = page.is_empty();
            self.page = page.into_iter();
        }
        Ok(self.page.next())
    }
}

#[derive(Default)]
struct Counted {
    status: Status,
    songs: u32,
    playlists: u32,
    changed: bool,
}

impl Counted {
    fn file(&mut self, path: &str) -> Result<(), Stopped> {
        let (count, most) = if is_playlist(path) {
            (&mut self.playlists, MOST_PLAYLISTS)
        } else {
            (&mut self.songs, MOST_TRACKS)
        };
        *count += 1;
        if *count > most {
            return Err(Stopped::Folder(Problem::TooLarge));
        }
        Ok(())
    }

    fn known(&mut self, held: &Held, waits: bool) {
        if !held.is_playlist() {
            match held.state {
                State::Ready => self.status.ready += 1,
                State::Unreadable => self.status.unreadable += 1,
                State::New => {}
            }
        }
        if waits {
            self.status.waiting += 1;
        }
    }
}

fn compare(folder: &str, files: &mut Files, known: &mut Pages, counted: &mut Counted) -> Result<(), Stopped> {
    let mut changes = Changes::default();
    let mut file = files.next()?;
    let mut held = known.find_map(Held::read);
    loop {
        let order = match (&file, &held) {
            (None, None) => break,
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (Some(file), Some(held)) => file.path.cmp(&held.path),
        };
        if let Some(found) = file.as_ref().filter(|_| order.is_le()) {
            counted.file(&found.path)?;
        }
        match (&file, &held) {
            (Some(found), _) if order.is_lt() => {
                counted.status.waiting += 1;
                counted.changed = true;
                changes.add(added(folder, found))?;
            }
            (_, Some(lost)) if order.is_gt() => {
                counted.changed = true;
                changes.add(gone(lost))?;
            }
            (Some(found), Some(kept)) => {
                let touched = found.stamp != kept.stamp;
                counted.known(kept, touched || kept.state == State::New);
                if touched {
                    changes.add([waits(kept, "changed")])?;
                }
            }
            _ => {}
        }
        if order.is_le() {
            file = files.next()?;
        }
        if order.is_ge() {
            held = known.find_map(Held::read);
        }
    }
    Ok(changes.write()?)
}

fn moved(folder: &str) -> Result<(), String> {
    let prefix = format!("{folder}/");
    if held::any(GONE, &prefix).is_none() {
        return Ok(());
    }
    for entry in held::every(WAITING, &prefix) {
        let Some(stamp) = entry.value.strip_prefix("new\n").filter(|_| entry.id.starts_with("t-")) else {
            continue;
        };
        let Some(before) = held::any(GONE, &gone_as(folder, stamp)) else {
            continue;
        };
        let path = entry.order.strip_prefix(&prefix).unwrap_or_default();
        let back = Held::new(before.id.clone(), folder, path, stamp);
        records::write(&[
            records::delete(GONE, &before.id),
            records::delete(FILES, &entry.id),
            records::delete(WAITING, &entry.id),
            records::put(FILES, back.entry()),
            waits(&back, "moved"),
        ])?;
    }
    let mut changes = Changes::default();
    let past = held::every(GONE, &prefix).skip(MOST_GONE);
    for entry in past {
        changes.add([records::delete(GONE, &entry.id)])?;
    }
    changes.write()
}

pub(crate) fn walk(folder: &str) -> Result<(Status, bool), Stopped> {
    let endings: Vec<&str> = SONGS.into_iter().chain(LISTS).collect();
    let mut walk = folders::walk(folder, &endings)?;
    let page = walk.next_files()?;
    let prefix = format!("{folder}/");
    if page.is_empty() && held::any(FILES, &prefix).is_some() {
        return Err(Stopped::Folder(Problem::Empty));
    }
    let mut files = Files {
        ended: page.is_empty(),
        page: page.into_iter(),
        walk,
    };
    let mut counted = Counted::default();
    compare(folder, &mut files, &mut held::every(FILES, &prefix), &mut counted)?;
    moved(folder)?;
    Ok((counted.status, counted.changed))
}

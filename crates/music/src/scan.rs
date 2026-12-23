use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::{Connection, Transaction, params};
use wordperch_content::audio::MOST_FILES;
use wordperch_music_api::Report;
use wordperch_store::{CachedReads as _, Result, Store, uuid};

use crate::files::{self, Found};
use crate::index::{self, Known};
use crate::playlist;
use crate::reader::Reader;

const ROWS: usize = 2_000;
const MOST_MISSING: i64 = 10_000;

enum Change<'a> {
    Added(&'a str, &'a str),
    Moved(&'a str, &'a str),
    Touched(&'a str),
    Back(&'a str),
    Gone(&'a str),
}

fn changes<'a>(known: &'a [Known], songs: &'a BTreeMap<String, String>) -> Vec<Change<'a>> {
    let mut changes = Vec::new();
    let by_path: HashMap<&str, &Known> = known.iter().map(|track| (track.path.as_str(), track)).collect();
    let mut gone: HashMap<&str, Vec<&Known>> = HashMap::new();
    for track in known {
        match songs.get(&track.path) {
            Some(stamp) if *stamp != track.stamp => changes.push(Change::Touched(&track.id)),
            Some(_) if track.missing => changes.push(Change::Back(&track.id)),
            Some(_) => {}
            None => {
                gone.entry(files::before_moving(&track.stamp)).or_default().push(track);
            }
        }
    }
    let mut kept = Vec::new();
    for (path, stamp) in songs {
        if by_path.contains_key(path.as_str()) {
            continue;
        }
        if let Some(track) = gone.get_mut(files::before_moving(stamp)).and_then(Vec::pop) {
            kept.push(track.id.as_str());
            changes.push(Change::Moved(&track.id, path));
        } else {
            changes.push(Change::Added(path, stamp));
        }
    }
    let left = known
        .iter()
        .filter(|track| !track.missing && !songs.contains_key(&track.path));
    changes.extend(
        left.filter(|track| !kept.contains(&track.id.as_str()))
            .map(|track| Change::Gone(&track.id)),
    );
    changes
}

fn count(number: usize) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn apply(tx: &Transaction<'_>, folder: &str, changes: &[Change<'_>]) -> Result<()> {
    for change in changes {
        match change {
            Change::Added(path, stamp) => {
                let title = index::name_of(path);
                tx.prepare_cached(
                    "INSERT INTO music_track(id, folder_id, path, stamp, state, title, words)
                     VALUES(?, ?, ?, ?, 'new', ?, ?)",
                )?
                .execute(params![
                    format!("t-{}", uuid()?),
                    folder,
                    path,
                    stamp,
                    title,
                    title.to_lowercase()
                ])?;
            }
            Change::Moved(id, path) => {
                tx.execute(
                    "UPDATE music_track SET path=?, state=iif(state IN ('ready', 'changed'), 'changed', 'new') WHERE id=?",
                    [path, id],
                )?;
            }
            Change::Touched(id) => {
                tx.execute(
                    "UPDATE music_track SET state=iif(state IN ('ready', 'changed'), 'changed', 'new') WHERE id=?",
                    [id],
                )?;
            }
            Change::Back(id) => {
                tx.execute("UPDATE music_track SET state='new' WHERE id=?", [id])?;
            }
            Change::Gone(id) => {
                tx.execute("UPDATE music_track SET state='missing' WHERE id=?", [id])?;
            }
        }
    }
    Ok(())
}

fn keep_playlists(store: &Store, folder: &str, dir: &File, found: &Found) -> Result<()> {
    let known: HashMap<String, (String, String)> = store.read(|db| -> Result<_> {
        let mut query = db.prepare_cached("SELECT path, id, stamp FROM music_playlist WHERE folder_id=?")?;
        let rows = query.query_map([folder], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })?;
    for (path, (id, _)) in &known {
        if !found.playlists.contains_key(path) {
            store.write(|tx| {
                tx.execute("DELETE FROM music_playlist WHERE id=?", [id])
                    .map(drop)
                    .map_err(wordperch_store::Error::from)
            })?;
        }
    }
    for (path, stamp) in &found.playlists {
        let before = known.get(path);
        if before.is_some_and(|(_, known)| known == stamp) {
            continue;
        }
        let read = files::open(dir, path).and_then(|file| playlist::read(path, file));
        let read = read.unwrap_or(playlist::Playlist {
            title: None,
            paths: Vec::new(),
        });
        let id = match before {
            Some((id, _)) => id.clone(),
            None => format!("p-{}", uuid()?),
        };
        let title = read.title.unwrap_or_else(|| index::name_of(path));
        store.write(|tx| -> Result<()> {
            tx.execute(
                "INSERT INTO music_playlist(id, folder_id, path, stamp, title) VALUES(?, ?, ?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET stamp=excluded.stamp, title=excluded.title",
                params![id, folder, path, stamp, title],
            )?;
            tx.execute("DELETE FROM music_playlist_entry WHERE playlist_id=?", [&id])?;
            let mut insert =
                tx.prepare_cached("INSERT INTO music_playlist_entry(playlist_id, position, path) VALUES(?, ?, ?)")?;
            for (position, song) in read.paths.iter().enumerate() {
                insert.execute(params![id, count(position), song])?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn walk(store: &Store, folder: &str, dir: &File) -> Result<std::result::Result<usize, &'static str>> {
    let found = match files::everything(dir) {
        Ok(found) => found,
        Err(trouble) => return Ok(Err(trouble.code())),
    };
    let known = store.read(|db| index::known(db, folder))?;
    if found.songs.is_empty() && found.playlists.is_empty() && known.iter().any(|track| !track.missing) {
        return Ok(Err("folder_empty"));
    }
    for some in changes(&known, &found.songs).chunks(ROWS) {
        store.write(|tx| apply(tx, folder, some))?;
    }
    store.write(|tx| -> Result<()> {
        tx.execute(
            "DELETE FROM music_track WHERE folder_id=?1 AND state='missing' AND rowid NOT IN
                (SELECT rowid FROM music_track WHERE folder_id=?1 AND state='missing' ORDER BY rowid DESC LIMIT ?2)",
            params![folder, MOST_MISSING],
        )?;
        tx.execute(
            "UPDATE music_folder SET skipped=? WHERE id=?",
            params![count(found.skipped), folder],
        )?;
        Ok(())
    })?;
    keep_playlists(store, folder, dir, &found)?;
    Ok(Ok(found.songs.len()))
}

fn read_some(
    store: &Store,
    reader: &dyn Reader,
    folder: &str,
    dir: &File,
    report: &mut Report,
) -> Result<std::result::Result<bool, &'static str>> {
    let waiting = store.read(|db| index::waiting(db, folder, count(MOST_FILES)))?;
    if waiting.is_empty() {
        return Ok(Ok(false));
    }
    let mut open = Vec::new();
    let mut gone = Vec::new();
    for track in waiting {
        match files::open(dir, &track.1).and_then(|file| Some((files::stamp(&file)?, file))) {
            Some((stamp, file)) => open.push((track, stamp, file)),
            None => gone.push(track.0),
        }
    }
    let paths: Vec<PathBuf> = open.iter().map(|(.., file)| files::shared(file)).collect();
    let answers = if paths.is_empty() {
        Vec::new()
    } else {
        match reader.tags(paths) {
            Some(answers) => answers,
            None => return Ok(Err("music_reader_unavailable")),
        }
    };
    report.read += answers.len();
    report.unplayable += answers.iter().filter(|tags| tags.is_none()).count();
    store.write(|tx| -> Result<()> {
        for ((track, stamp, _), tags) in open.iter().zip(&answers) {
            index::read(tx, folder, track, stamp, tags.as_ref())?;
        }
        for id in &gone {
            tx.execute("UPDATE music_track SET state='missing' WHERE id=?", [id])?;
        }
        Ok(())
    })?;
    Ok(Ok(true))
}

fn one(
    store: &Store,
    reader: &dyn Reader,
    root: &Path,
    folder: &(String, String),
    until: Instant,
    report: &mut Report,
) -> Result<std::result::Result<(), &'static str>> {
    let (id, directory) = folder;
    let Some(dir) = files::folder(root, directory) else {
        return Ok(Err("folder_unavailable"));
    };
    match walk(store, id, &dir)? {
        Ok(songs) => report.found += songs,
        Err(code) => return Ok(Err(code)),
    }
    while Instant::now() < until {
        match read_some(store, reader, id, &dir, report)? {
            Ok(true) => {}
            Ok(false) => break,
            Err(code) => return Ok(Err(code)),
        }
    }
    Ok(Ok(()))
}

fn left(db: &Connection, folder: &str) -> Result<usize> {
    let waiting: i64 = db.query_row_cached(
        "SELECT count(*) FROM music_track WHERE folder_id=? AND state IN ('new', 'changed')",
        [folder],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(waiting).unwrap_or_default())
}

pub(crate) fn run(store: &Store, reader: &dyn Reader, root: &Path, budget: Duration, now: i64) -> Result<Report> {
    let until = Instant::now() + budget;
    let folders: Vec<(String, String)> = store.read(|db| -> Result<_> {
        let mut query =
            db.prepare_cached("SELECT id, directory FROM music_folder ORDER BY coalesce(scanned_at, 0), id")?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })?;
    let mut report = Report::default();
    for folder in &folders {
        let failure = one(store, reader, root, folder, until, &mut report)?.err();
        store.write(|tx| -> Result<()> {
            tx.execute(
                "UPDATE music_folder SET scanned_at=?, failure=? WHERE id=?",
                params![now, failure, folder.0],
            )?;
            Ok(())
        })?;
        if failure.is_none() {
            report.remaining += store.read(|db| left(db, &folder.0))?;
        }
    }
    Ok(report)
}

use std::path::Path;

use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};
use wordperch_content::audio::{AudioFormat, Tags};
use wordperch_music_api::{Details, Folder, Format, Item, Kind, MOST_FOLDERS, Overview, View};
use wordperch_store::{CachedReads as _, Error, Result, uuid};

use crate::files;

const FORMATS: [(AudioFormat, Format, &str); 6] = [
    (AudioFormat::Mp3, Format::Mp3, "mp3"),
    (AudioFormat::M4a, Format::M4a, "m4a"),
    (AudioFormat::Flac, Format::Flac, "flac"),
    (AudioFormat::Wav, Format::Wav, "wav"),
    (AudioFormat::Ogg, Format::Ogg, "ogg"),
    (AudioFormat::Opus, Format::Opus, "opus"),
];

pub(crate) fn format_name(format: AudioFormat) -> &'static str {
    FORMATS
        .iter()
        .find(|(known, ..)| *known == format)
        .map_or("mp3", |(.., name)| *name)
}

fn format_of(name: &str) -> Option<Format> {
    FORMATS
        .iter()
        .find(|(.., known)| *known == name)
        .map(|(_, format, _)| *format)
}

pub(crate) fn overview(db: &Connection, root: &Path) -> Result<Overview> {
    let mut query = db.prepare_cached(
        "SELECT id, directory, scanned_at, failure, skipped,
            (SELECT count(*) FROM music_track WHERE folder_id=f.id AND state IN ('ready', 'changed')),
            (SELECT count(*) FROM music_playlist WHERE folder_id=f.id),
            (SELECT count(*) FROM music_track WHERE folder_id=f.id AND state='unplayable'),
            (SELECT count(*) FROM music_track WHERE folder_id=f.id AND state IN ('new', 'changed'))
         FROM music_folder f ORDER BY directory COLLATE NOCASE",
    )?;
    let folders = query.query_map([], |row| {
        Ok(Folder {
            id: row.get(0)?,
            directory: row.get(1)?,
            scanned_at: row.get(2)?,
            failure: row.get(3)?,
            skipped: row.get(4)?,
            tracks: row.get(5)?,
            playlists: row.get(6)?,
            unplayable: row.get(7)?,
            waiting: row.get(8)?,
        })
    })?;
    let folders: Vec<Folder> = folders.collect::<rusqlite::Result<_>>()?;
    let directories = files::directories(root);
    let reachable = directories.is_some();
    let available = directories
        .unwrap_or_default()
        .into_iter()
        .filter(|name| {
            !folders
                .iter()
                .any(|folder| folder.directory == *name || folder.directory.is_empty())
        })
        .collect();
    Ok(Overview {
        folders,
        available,
        reachable,
    })
}

pub(crate) fn choose(tx: &Transaction<'_>, root: &Path, directory: &str, now: i64) -> Result<String> {
    let chosen: Vec<(String, String)> = tx
        .prepare_cached("SELECT id, directory FROM music_folder")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some((id, _)) = chosen.iter().find(|(_, other)| other == directory) {
        return Ok(id.clone());
    }
    if directory.contains('/') || files::folder(root, directory).is_none() {
        return Err(Error::Failure("music_folder_unavailable"));
    }
    if !chosen.is_empty() && (directory.is_empty() || chosen.iter().any(|(_, other)| other.is_empty())) {
        return Err(Error::Failure("music_folder_overlaps"));
    }
    if chosen.len() >= MOST_FOLDERS {
        return Err(Error::Failure("too_many_music_folders"));
    }
    let id = uuid()?;
    tx.execute(
        "INSERT INTO music_folder(id, directory, added_at) VALUES(?, ?, ?)",
        params![id, directory, now],
    )?;
    Ok(id)
}

pub(crate) fn remove(tx: &Transaction<'_>, id: &str) -> Result<bool> {
    Ok(tx.execute("DELETE FROM music_folder WHERE id=?", [id])? > 0)
}

pub(crate) struct File {
    pub(crate) directory: String,
    pub(crate) path: String,
    pub(crate) stamp: String,
    pub(crate) format: Option<Format>,
}

fn file_of(row: &Row<'_>) -> rusqlite::Result<File> {
    let format: Option<String> = row.get(3)?;
    Ok(File {
        directory: row.get(0)?,
        path: row.get(1)?,
        stamp: row.get(2)?,
        format: format.as_deref().and_then(format_of),
    })
}

pub(crate) fn file(db: &Connection, track: &str) -> Result<Option<File>> {
    Ok(db
        .query_row_cached(
            "SELECT directory, path, stamp, format FROM music_track t JOIN music_folder f ON f.id=t.folder_id
             WHERE t.id=? AND state IN ('ready', 'changed')",
            [track],
            file_of,
        )
        .optional()?)
}

pub(crate) fn files(db: &Connection, item: &Item, most: u32) -> Result<Vec<File>> {
    let mut query = match item.kind {
        Kind::Track => db.prepare_cached("SELECT directory, path, stamp, format FROM music_track t JOIN music_folder f ON f.id=t.folder_id
             WHERE t.id=?1 LIMIT ?2")?,
        Kind::Album => db.prepare_cached("SELECT directory, path, stamp, format FROM music_track t JOIN music_folder f ON f.id=t.folder_id
             WHERE album=?1 AND album IS NOT NULL AND state IN ('ready', 'changed') ORDER BY disc, number, title COLLATE NOCASE, t.id LIMIT ?2")?,
        Kind::Playlist => db.prepare_cached("SELECT directory, t.path, t.stamp, format FROM music_playlist p
             JOIN music_playlist_entry e ON e.playlist_id=p.id
             JOIN music_track t ON t.folder_id=p.folder_id AND t.path=e.path
             JOIN music_folder f ON f.id=t.folder_id
             WHERE p.id=?1 AND state IN ('ready', 'changed') ORDER BY e.position LIMIT ?2")?,
    };
    let rows = query.query_map(params![item.id, most], file_of)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

const ALBUMS: &str = "SELECT album AS id, 'album' AS kind, min(album_title) AS title
     FROM music_track WHERE album IS NOT NULL AND state IN ('ready', 'changed') GROUP BY album";
const PLAYLISTS: &str = "SELECT id, 'playlist' AS kind, title, lower(title) AS words FROM music_playlist p WHERE EXISTS
    (SELECT 1 FROM music_playlist_entry e JOIN music_track t ON t.folder_id=p.folder_id AND t.path=e.path
     WHERE e.playlist_id=p.id AND state IN ('ready', 'changed'))";
const TRACKS: &str = "SELECT id, 'track' AS kind, title, words FROM music_track WHERE state IN ('ready', 'changed')";

fn item_of(row: &Row<'_>) -> rusqlite::Result<Item> {
    let kind: String = row.get(1)?;
    Ok(Item {
        id: row.get(0)?,
        kind: match kind.as_str() {
            "album" => Kind::Album,
            "playlist" => Kind::Playlist,
            _ => Kind::Track,
        },
        title: row.get(2)?,
    })
}

pub(crate) fn find(db: &Connection, id: &str) -> Result<Option<Item>> {
    let mut query = match id.get(..2) {
        Some("t-") => db.prepare_cached(
            "SELECT id, 'track', title FROM music_track WHERE id=? AND state IN ('ready', 'changed')",
        )?,
        Some("p-") => db.prepare_cached(&format!("SELECT id, kind, title FROM ({PLAYLISTS}) WHERE id=?"))?,
        Some("a-") => db.prepare_cached(
            "SELECT album, 'album', min(album_title) FROM music_track
             WHERE album=? AND album IS NOT NULL AND state IN ('ready', 'changed') GROUP BY album",
        )?,
        Some(_) | None => return Ok(None),
    };
    Ok(query.query_row([id], item_of).optional()?)
}

fn listed(db: &Connection, all: &str, after: Option<&str>, most: u32) -> Result<Vec<Item>> {
    let start = match after {
        None => None,
        Some(id) => Some(find(db, id)?.ok_or(Error::Failure("music_not_found"))?),
    };
    let from = if start.is_some() {
        "WHERE (title COLLATE NOCASE, id) > (?1, ?2)"
    } else {
        "WHERE ?1 IS NULL AND ?2 IS NULL"
    };
    let sql = format!("SELECT id, kind, title FROM ({all}) {from} ORDER BY title COLLATE NOCASE, id LIMIT ?3");
    let mut query = db.prepare_cached(&sql)?;
    let (title, id) = start.map_or((None, None), |item| (Some(item.title), Some(item.id)));
    let rows = query.query_map(params![title, id, most], item_of)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn searched(db: &Connection, words: &str, skip: u32, most: u32) -> Result<Vec<Item>> {
    let words: Vec<String> = words
        .to_lowercase()
        .split_whitespace()
        .take(8)
        .map(str::to_owned)
        .collect();
    let word = |at: usize| words.get(at).map_or("", String::as_str);
    let every = (1..=8)
        .map(|n| format!("instr(words, ?{n}) > 0"))
        .collect::<Vec<_>>()
        .join(" AND ");
    let albums = "SELECT album AS id, 'album' AS kind, min(album_title) AS title,
            min(lower(album_title || ' ' || coalesce(album_artist, artist, ''))) AS words
         FROM music_track WHERE album IS NOT NULL AND state IN ('ready', 'changed') GROUP BY album";
    let sql = format!(
        "SELECT id, kind, title FROM ({albums} UNION ALL {PLAYLISTS} UNION ALL {TRACKS}) WHERE {every}
         ORDER BY kind, title COLLATE NOCASE, id LIMIT ?9 OFFSET ?10"
    );
    let mut query = db.prepare_cached(&sql)?;
    let rows = query.query_map(
        params![
            word(0),
            word(1),
            word(2),
            word(3),
            word(4),
            word(5),
            word(6),
            word(7),
            most,
            skip
        ],
        item_of,
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn inside(db: &Connection, id: &str, skip: u32, most: u32) -> Result<Vec<Item>> {
    let mut query = match find(db, id)?.map(|item| item.kind) {
        Some(Kind::Album) => db.prepare_cached("SELECT id, 'track', title FROM music_track WHERE album=?1 AND album IS NOT NULL AND state IN ('ready', 'changed')
             ORDER BY disc, number, title COLLATE NOCASE, id LIMIT ?2 OFFSET ?3")?,
        Some(Kind::Playlist) => db.prepare_cached("SELECT t.id, 'track', t.title FROM music_playlist p JOIN music_playlist_entry e ON e.playlist_id=p.id
             JOIN music_track t ON t.folder_id=p.folder_id AND t.path=e.path
             WHERE p.id=?1 AND state IN ('ready', 'changed') ORDER BY e.position LIMIT ?2 OFFSET ?3")?,
        Some(Kind::Track) | None => return Err(Error::Failure("music_not_found")),
    };
    let rows = query.query_map(params![id, most, skip], item_of)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn browse(
    db: &Connection,
    view: &View,
    cursor: Option<&str>,
    limit: u32,
) -> Result<(Vec<Item>, Option<String>)> {
    let most = limit.saturating_add(1);
    let counted = matches!(view, View::Search(_) | View::Inside(_));
    let skip = if counted {
        cursor
            .map_or(Ok(0), str::parse)
            .map_err(|_| Error::Failure("music_not_found"))?
    } else {
        0
    };
    let mut items = match view {
        View::Albums => listed(db, ALBUMS, cursor, most),
        View::Playlists => listed(db, PLAYLISTS, cursor, most),
        View::Tracks => listed(db, TRACKS, cursor, most),
        View::Search(words) => searched(db, words, skip, most),
        View::Inside(id) => inside(db, id, skip, most),
    }?;
    let page = usize::try_from(limit).unwrap_or(usize::MAX);
    let more = items.len() > page;
    items.truncate(page);
    let next = if counted {
        Some(skip.saturating_add(limit).to_string())
    } else {
        items.last().map(|item| item.id.clone())
    };
    Ok((items, next.filter(|_| more)))
}

fn details(db: &Connection, id: &str) -> Result<Option<Details>> {
    let mut query = match id.get(..2) {
        Some("t-") => db.prepare_cached(
            "SELECT artist, album_title, number, disc, seconds, year, genre FROM music_track
             WHERE id=? AND state IN ('ready', 'changed')",
        )?,
        Some("a-") => db.prepare_cached(
            "SELECT coalesce(min(album_artist), CASE WHEN count(DISTINCT artist)=1 THEN min(artist) END), NULL, NULL,
                NULL, sum(seconds), min(year), CASE WHEN count(DISTINCT genre)=1 THEN min(genre) END
             FROM music_track WHERE album=? AND album IS NOT NULL AND state IN ('ready', 'changed') GROUP BY album",
        )?,
        Some("p-") => db.prepare_cached(
            "SELECT CASE WHEN count(DISTINCT artist)=1 THEN min(artist) END, NULL, NULL, NULL, sum(seconds), NULL, NULL
             FROM music_playlist p JOIN music_playlist_entry e ON e.playlist_id=p.id
             JOIN music_track t ON t.folder_id=p.folder_id AND t.path=e.path
             WHERE p.id=? AND state IN ('ready', 'changed') GROUP BY p.id",
        )?,
        Some(_) | None => return Ok(None),
    };
    let row = query.query_row([id], |row| {
        Ok(Details {
            id: id.to_owned(),
            artist: row.get(0)?,
            album: row.get(1)?,
            track: row.get(2)?,
            disc: row.get(3)?,
            seconds: row.get(4)?,
            year: row.get(5)?,
            genre: row.get(6)?,
        })
    });
    Ok(row.optional()?)
}

pub(crate) fn describe(db: &Connection, ids: &[String]) -> Result<Vec<Details>> {
    let mut found = Vec::new();
    for id in ids {
        found.extend(details(db, id)?);
    }
    Ok(found)
}

pub(crate) struct Known {
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) stamp: String,
    pub(crate) missing: bool,
}

pub(crate) fn known(db: &Connection, folder: &str) -> Result<Vec<Known>> {
    let mut query = db.prepare_cached("SELECT id, path, stamp, state='missing' FROM music_track WHERE folder_id=?")?;
    let rows = query.query_map([folder], |row| {
        Ok(Known {
            id: row.get(0)?,
            path: row.get(1)?,
            stamp: row.get(2)?,
            missing: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn waiting(db: &Connection, folder: &str, most: i64) -> Result<Vec<(String, String)>> {
    let mut query = db.prepare_cached(
        "SELECT id, path FROM music_track WHERE folder_id=? AND state IN ('new', 'changed') ORDER BY rowid LIMIT ?",
    )?;
    let rows = query.query_map(params![folder, most], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn album(folder: &str, path: &str, tags: &Tags) -> Option<String> {
    use sha2::{Digest as _, Sha256};
    let title = tags.album.as_deref()?;
    let whose = tags.album_artist.as_deref().map_or_else(
        || format!("in {}", path.rsplit_once('/').map_or("", |(dir, _)| dir)),
        |artist| format!("by {}", artist.to_lowercase()),
    );
    let key = Sha256::digest(format!("{folder}\0{whose}\0{}", title.to_lowercase()));
    let hex = wordperch_content::blocks::hex(&key);
    Some(format!("a-{}", hex.get(..32)?))
}

pub(crate) fn name_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem).trim();
    let plain = if stem.is_empty() { name } else { stem };
    plain.chars().take(300).collect()
}

pub(crate) fn read(
    tx: &Transaction<'_>,
    folder: &str,
    track: &(String, String),
    stamp: &str,
    tags: Option<&Tags>,
) -> Result<()> {
    let (id, path) = track;
    let Some(tags) = tags else {
        tx.execute(
            "UPDATE music_track SET state='unplayable', stamp=?, album=NULL WHERE id=?",
            [stamp, id],
        )?;
        return Ok(());
    };
    let title = tags.title.clone().unwrap_or_else(|| name_of(path));
    let words = [Some(title.as_str()), tags.artist.as_deref(), tags.album.as_deref()];
    let words: Vec<String> = words.into_iter().flatten().map(str::to_lowercase).collect();
    tx.prepare_cached(
        "UPDATE music_track SET state='ready', stamp=?, format=?, title=?, artist=?, album=?, album_title=?,
            album_artist=?, disc=?, number=?, seconds=?, year=?, genre=?, words=? WHERE id=?",
    )?
    .execute(params![
        stamp,
        format_name(tags.format),
        title,
        tags.artist,
        album(folder, path, tags),
        tags.album,
        tags.album_artist,
        tags.disc,
        tags.number,
        tags.seconds,
        tags.year,
        tags.genre,
        words.join(" "),
        id,
    ])?;
    Ok(())
}

use std::collections::BTreeMap;
use std::fs::File;
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};

const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
const DEEPEST: usize = 32;
const LONGEST_PATH: usize = 2048;
const MOST_ENTRIES: usize = 250_000;
pub(crate) const MOST_TRACKS: usize = 100_000;
const MOST_PLAYLISTS: usize = 5_000;
const COVERS: [&str; 3] = ["cover", "folder", "front"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble {
    Unavailable,
    TooLarge,
}

impl Trouble {
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Unavailable => "folder_unavailable",
            Self::TooLarge => "folder_too_large",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sort {
    Song,
    Playlist,
}

#[derive(Debug, Default)]
pub(crate) struct Found {
    pub(crate) songs: BTreeMap<String, String>,
    pub(crate) playlists: BTreeMap<String, String>,
    pub(crate) skipped: usize,
    entries: usize,
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name.len() <= 255
        && !name.contains('/')
        && !name.chars().any(char::is_control)
}

pub(crate) fn sort(name: &str) -> Option<Sort> {
    let (_, suffix) = name.rsplit_once('.')?;
    match suffix.to_ascii_lowercase().as_str() {
        "mp3" | "m4a" | "flac" | "wav" | "ogg" | "oga" | "opus" => Some(Sort::Song),
        "m3u" | "m3u8" => Some(Sort::Playlist),
        _ => None,
    }
}

fn root(path: &Path) -> Option<File> {
    fs::open(path, READ | OFlags::DIRECTORY, Mode::empty())
        .map(File::from)
        .ok()
}

fn enter(parent: &File, name: &str) -> Option<File> {
    if !plain(name) {
        return None;
    }
    fs::openat(parent, name, READ | OFlags::DIRECTORY, Mode::empty())
        .map(File::from)
        .ok()
}

pub(crate) fn folder(path: &Path, directory: &str) -> Option<File> {
    let top = root(path)?;
    if directory.is_empty() {
        return Some(top);
    }
    directory.split('/').try_fold(top, |parent, name| enter(&parent, name))
}

fn leaf(dir: &File, name: &str) -> Option<File> {
    if !plain(name) {
        return None;
    }
    let file = File::from(fs::openat(dir, name, READ, Mode::empty()).ok()?);
    file.metadata().ok()?.is_file().then_some(file)
}

pub(crate) fn open(folder: &File, path: &str) -> Option<File> {
    if path.len() > LONGEST_PATH {
        return None;
    }
    match path.rsplit_once('/') {
        None => leaf(folder, path),
        Some((parents, name)) => {
            let top = folder.try_clone().ok()?;
            let parent = parents.split('/').try_fold(top, |parent, name| enter(&parent, name))?;
            leaf(&parent, name)
        }
    }
}

pub(crate) fn stamp(file: &File) -> Option<String> {
    let meta = file.metadata().ok()?;
    Some(format!(
        "{}:{}:{}:{}.{}/{}.{}",
        meta.dev(),
        meta.ino(),
        meta.len(),
        meta.mtime(),
        meta.mtime_nsec(),
        meta.ctime(),
        meta.ctime_nsec()
    ))
}

pub(crate) fn before_moving(stamp: &str) -> &str {
    stamp.split_once('/').map_or(stamp, |(same, _)| same)
}

pub(crate) fn shared(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd()))
}

fn names(dir: &File, found: &mut Found) -> Result<Vec<(String, FileType)>, Trouble> {
    let mut names = Vec::new();
    for entry in fs::Dir::read_from(dir).map_err(|_| Trouble::Unavailable)? {
        let entry = entry.map_err(|_| Trouble::Unavailable)?;
        let raw = entry.file_name();
        if raw.to_bytes().starts_with(b".") {
            continue;
        }
        found.entries += 1;
        if found.entries > MOST_ENTRIES {
            return Err(Trouble::TooLarge);
        }
        let Some(name) = raw.to_str().ok().filter(|name| plain(name)) else {
            found.skipped += 1;
            continue;
        };
        let Ok(stat) = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) else {
            continue;
        };
        let kind = FileType::from_raw_mode(stat.st_mode);
        names.push((name.to_owned(), kind));
    }
    names.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(names)
}

fn walk(dir: &File, prefix: &str, depth: usize, found: &mut Found) -> Result<(), Trouble> {
    for (name, kind) in names(dir, found)? {
        let path = format!("{prefix}{name}");
        if kind == FileType::Directory {
            if depth >= DEEPEST || path.len() > LONGEST_PATH {
                found.skipped += 1;
            } else if let Some(inner) = enter(dir, &name) {
                walk(&inner, &format!("{path}/"), depth + 1, found)?;
            } else {
                found.skipped += 1;
            }
            continue;
        }
        let Some(sort) = sort(&name) else {
            found.skipped += usize::from(kind == FileType::Symlink);
            continue;
        };
        let plain = kind == FileType::RegularFile && path.len() <= LONGEST_PATH;
        let stamp = if plain {
            leaf(dir, &name).as_ref().and_then(stamp)
        } else {
            None
        };
        let Some(stamp) = stamp else {
            found.skipped += 1;
            continue;
        };
        match sort {
            Sort::Song => found.songs.insert(path, stamp),
            Sort::Playlist => found.playlists.insert(path, stamp),
        };
        if found.songs.len() > MOST_TRACKS || found.playlists.len() > MOST_PLAYLISTS {
            return Err(Trouble::TooLarge);
        }
    }
    Ok(())
}

pub(crate) fn everything(folder: &File) -> Result<Found, Trouble> {
    let mut found = Found::default();
    walk(folder, "", 0, &mut found)?;
    Ok(found)
}

pub(crate) fn directories(path: &Path) -> Option<Vec<String>> {
    let top = root(path)?;
    let names = names(&top, &mut Found::default()).ok()?;
    let inner = names.into_iter().filter(|(_, kind)| *kind == FileType::Directory);
    Some(inner.map(|(name, _)| name).collect())
}

pub(crate) fn picture_beside(folder: &File, song: &str) -> Option<File> {
    let dir = match song.rsplit_once('/') {
        None => folder.try_clone().ok()?,
        Some((parents, _)) => parents
            .split('/')
            .try_fold(folder.try_clone().ok()?, |parent, name| enter(&parent, name))?,
    };
    let names = names(&dir, &mut Found::default()).ok()?;
    COVERS.iter().find_map(|wanted| {
        let (name, _) = names.iter().find(|(name, kind)| {
            let name = name.to_lowercase();
            let picture = name
                .rsplit_once('.')
                .is_some_and(|(stem, suffix)| stem == *wanted && matches!(suffix, "jpg" | "jpeg" | "png"));
            *kind == FileType::RegularFile && picture
        })?;
        leaf(&dir, name)
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn tree() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        std::fs::create_dir_all(root.join("Quiet/deep")).unwrap();
        for name in [
            "secret.mp3",
            "music/Quiet/a.mp3",
            "music/Quiet/deep/b.FLAC",
            "music/other.mp3",
        ] {
            std::fs::write(dir.path().join(name), name).unwrap();
        }
        (dir, root)
    }

    #[test]
    fn only_plain_files_inside_the_folder_open() {
        let (dir, root) = tree();
        let quiet = folder(&root, "Quiet").unwrap();
        symlink(dir.path().join("secret.mp3"), root.join("Quiet/link.mp3")).unwrap();
        symlink(dir.path(), root.join("Quiet/up")).unwrap();
        std::fs::hard_link(dir.path().join("secret.mp3"), root.join("Quiet/hard.mp3")).unwrap();
        for path in ["a.mp3", "deep/b.FLAC", "hard.mp3"] {
            assert!(open(&quiet, path).is_some(), "{path}");
        }
        for path in [
            "",
            ".",
            "..",
            "../other.mp3",
            "deep/../a.mp3",
            "deep//b.FLAC",
            "/etc/passwd",
            "link.mp3",
            "up/secret.mp3",
            "deep",
            "a.mp3/",
            "a.mp3\0",
        ] {
            assert!(open(&quiet, path).is_none(), "{path:?}");
        }
        let found = everything(&quiet).unwrap();
        assert_eq!(
            found.songs.keys().collect::<Vec<_>>(),
            ["a.mp3", "deep/b.FLAC", "hard.mp3"]
        );
        assert_eq!(found.skipped, 2);
    }

    #[test]
    fn a_folder_that_is_a_link_or_above_the_root_is_never_entered() {
        let (dir, root) = tree();
        symlink(dir.path(), root.join("away")).unwrap();
        for directory in ["away", "..", "Quiet/..", "/", "Quiet/", "missing", "other.mp3"] {
            assert!(folder(&root, directory).is_none(), "{directory}");
        }
        assert_eq!(directories(&root).unwrap(), ["Quiet"]);
        let link = dir.path().join("root");
        symlink(&root, &link).unwrap();
        assert!(folder(&link, "").is_none());
    }

    #[test]
    fn folders_nested_without_end_stop_the_walk_not_the_server() {
        let (_dir, root) = tree();
        let mut path = root.join("Quiet");
        for _ in 0..40 {
            path.push("d");
        }
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("lost.mp3"), "x").unwrap();
        let found = everything(&folder(&root, "Quiet").unwrap()).unwrap();
        assert_eq!((found.songs.len(), found.skipped), (2, 1));
    }
}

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
const COVERS: [&str; 3] = ["cover", "folder", "front"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble {
    Unavailable,
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) stamp: String,
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name.len() <= 255
        && !name.contains('/')
        && !name.chars().any(char::is_control)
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

pub(crate) fn shared(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd()))
}

type Named = (String, FileType);

#[derive(Debug, Default)]
struct Seen {
    entries: usize,
    skipped: u32,
}

fn names(dir: &File, seen: &mut Seen) -> Result<Vec<Named>, Trouble> {
    let mut names = Vec::new();
    for entry in fs::Dir::read_from(dir).map_err(|_| Trouble::Unavailable)? {
        let entry = entry.map_err(|_| Trouble::Unavailable)?;
        let raw = entry.file_name();
        if raw.to_bytes().starts_with(b".") {
            continue;
        }
        seen.entries += 1;
        if seen.entries > MOST_ENTRIES {
            return Err(Trouble::TooLarge);
        }
        let Some(name) = raw.to_str().ok().filter(|name| plain(name)) else {
            seen.skipped += 1;
            continue;
        };
        let Ok(stat) = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) else {
            continue;
        };
        names.push((name.to_owned(), FileType::from_raw_mode(stat.st_mode)));
    }
    Ok(names)
}

fn in_path_order((name, kind): &Named) -> String {
    let slash = if *kind == FileType::Directory { "/" } else { "" };
    format!("{name}{slash}")
}

#[derive(Debug)]
struct Level {
    dir: File,
    prefix: String,
    names: std::vec::IntoIter<Named>,
}

#[derive(Debug)]
pub(crate) struct Walk {
    levels: Vec<Level>,
    seen: Seen,
    endings: Vec<String>,
    failed: Option<Trouble>,
}

impl Walk {
    pub(crate) fn new(folder: File, endings: Vec<String>) -> Self {
        let mut walk = Self {
            levels: Vec::new(),
            seen: Seen::default(),
            endings,
            failed: None,
        };
        walk.failed = walk.descend(folder, String::new()).err();
        walk
    }

    pub(crate) const fn skipped(&self) -> u32 {
        self.seen.skipped
    }

    fn descend(&mut self, dir: File, prefix: String) -> Result<(), Trouble> {
        let mut names = names(&dir, &mut self.seen)?;
        names.sort_by_cached_key(in_path_order);
        self.levels.push(Level {
            dir,
            prefix,
            names: names.into_iter(),
        });
        Ok(())
    }

    fn wanted(&self, name: &str) -> bool {
        let suffix = name.rsplit_once('.').map(|(_, suffix)| suffix);
        suffix.is_some_and(|suffix| self.endings.iter().any(|ending| ending.eq_ignore_ascii_case(suffix)))
    }

    fn step(&mut self, page: &mut Vec<Entry>) -> Result<bool, Trouble> {
        let Some(level) = self.levels.last_mut() else {
            return Ok(false);
        };
        let Some((name, kind)) = level.names.next() else {
            self.levels.pop();
            return Ok(true);
        };
        let path = format!("{}{name}", level.prefix);
        if kind == FileType::Directory {
            let inner = enter(&level.dir, &name).filter(|_| path.len() <= LONGEST_PATH);
            match inner.filter(|_| self.levels.len() <= DEEPEST) {
                Some(inner) => self.descend(inner, format!("{path}/"))?,
                None => self.seen.skipped += 1,
            }
        } else if self.wanted(&name) {
            let readable = kind == FileType::RegularFile && path.len() <= LONGEST_PATH;
            let file = readable
                .then(|| self.levels.last().and_then(|level| leaf(&level.dir, &name)))
                .flatten();
            let entry = file.and_then(|file| described(&file, path));
            self.seen.skipped += u32::from(entry.is_none());
            page.extend(entry);
        } else {
            self.seen.skipped += u32::from(kind == FileType::Symlink);
        }
        Ok(true)
    }

    pub(crate) fn next(&mut self, most: usize) -> Result<Vec<Entry>, Trouble> {
        let mut page = Vec::new();
        while page.len() < most && self.failed.is_none() {
            match self.step(&mut page) {
                Ok(true) => {}
                Ok(false) => break,
                Err(trouble) => self.failed = Some(trouble),
            }
        }
        self.failed.map_or(Ok(page), Err)
    }
}

pub(crate) fn described(file: &File, path: String) -> Option<Entry> {
    Some(Entry {
        path,
        size: file.metadata().ok()?.len(),
        stamp: stamp(file)?,
    })
}

pub(crate) fn directories(path: &Path) -> Option<Vec<String>> {
    let top = root(path)?;
    let mut names = names(&top, &mut Seen::default()).ok()?;
    names.sort_by(|a, b| a.0.cmp(&b.0));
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
    let names = names(&dir, &mut Seen::default()).ok()?;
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

    fn walked(folder: File) -> (Vec<String>, u32) {
        let mut walk = Walk::new(folder, vec!["mp3".to_owned(), "flac".to_owned()]);
        let mut paths = Vec::new();
        loop {
            let page = walk.next(2).unwrap();
            if page.is_empty() {
                return (paths, walk.skipped());
            }
            assert!(page.len() <= 2);
            paths.extend(page.into_iter().map(|entry| entry.path));
        }
    }

    #[test]
    fn files_come_in_the_order_of_their_whole_paths() {
        let dir = tempfile::tempdir().unwrap();
        for path in [
            "a/z.mp3",
            "a.mp3",
            "a-b.mp3",
            "a0.mp3",
            "a/b/c.mp3",
            "a b/x.mp3",
            "\u{e9}/x.mp3",
            "notes.txt",
        ] {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let (paths, _) = walked(folder(dir.path(), "").unwrap());
        let mut sorted = paths.clone();
        sorted.sort();
        assert_eq!(paths, sorted);
        assert_eq!(paths.len(), 7);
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
        let (paths, skipped) = walked(quiet);
        assert_eq!(paths, ["a.mp3", "deep/b.FLAC", "hard.mp3"]);
        assert_eq!(skipped, 2);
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
        let (paths, skipped) = walked(folder(&root, "Quiet").unwrap());
        assert_eq!((paths.len(), skipped), (2, 1));
    }
}

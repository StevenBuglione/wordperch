use std::collections::BTreeMap;
use std::fs::{File, Metadata};
use std::io::{Read as _, Write as _};
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use crate::metadata;
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use wordperch_folders_api::{Incoming, UPLOAD_LIMIT};
use wordperch_store::{Error, Result};

const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
pub(crate) const INVALID: Error = Error::Failure("invalid_library_path");
pub(crate) const OFFLINE: Error = Error::Failure("folder_unavailable");
pub(crate) const CHANGED: Error = Error::Failure("folder_changed");

pub(crate) fn component(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name.trim() == name
        && name.len() <= 255
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
}

pub(crate) type Wanted = fn(&str) -> bool;

fn book(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, suffix)| {
        matches!(
            suffix.to_ascii_lowercase().as_str(),
            "epub" | "fb2" | "pdf" | "cbz" | "cb7" | "cbr"
        )
    })
}

pub(crate) fn root(path: &Path) -> Result<File> {
    fs::open(path, READ | OFlags::DIRECTORY, Mode::empty())
        .map(File::from)
        .map_err(|_| OFFLINE)
}

pub(crate) fn directory(parent: &File, name: &str) -> Result<File> {
    if !component(name) {
        return Err(INVALID);
    }
    fs::openat(parent, name, READ | OFlags::DIRECTORY, Mode::empty())
        .map(File::from)
        .map_err(|_| OFFLINE)
}

pub(crate) fn anchored(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

pub(crate) fn fingerprint(file: &File) -> Result<String> {
    let stat = file.metadata().map_err(|_| OFFLINE)?;
    Ok(format!("{}:{}", stat.dev(), stat.ino()))
}

pub(crate) fn stamp(meta: &Metadata) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        meta.ino(),
        meta.len(),
        meta.mtime(),
        meta.mtime_nsec(),
        meta.ctime(),
        meta.ctime_nsec()
    )
}

pub(crate) fn open(dir: &File, path: &str) -> Result<File> {
    open_one(dir, path, book)
}

pub(crate) fn open_one(dir: &File, path: &str, wanted: Wanted) -> Result<File> {
    let mut parts = path.split('/');
    let leaf = parts.next_back().ok_or(INVALID)?;
    if !component(leaf) || !wanted(leaf) {
        return Err(INVALID);
    }
    let mut parent = dir.try_clone().map_err(|_| OFFLINE)?;
    for part in parts {
        parent = directory(&parent, part)?;
    }
    let file = File::from(fs::openat(parent, leaf, READ, Mode::empty()).map_err(|_| OFFLINE)?);
    let meta = file.metadata().map_err(|_| OFFLINE)?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(INVALID);
    }
    Ok(file)
}

fn items(dir: &File, wanted: Wanted) -> Result<Vec<(String, FileType)>> {
    let mut entries = Vec::new();
    for result in fs::Dir::read_from(dir).map_err(|_| OFFLINE)? {
        let entry = result.map_err(|_| OFFLINE)?;
        let Ok(name) = entry.file_name().to_str() else { continue };
        if !component(name) {
            continue;
        }
        let stat = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| OFFLINE)?;
        let kind = FileType::from_raw_mode(stat.st_mode);
        if kind == FileType::Directory || (kind == FileType::RegularFile && stat.st_nlink == 1 && wanted(name)) {
            entries.push((name.to_owned(), kind));
        }
        if entries.len() > 250_000 {
            return Err(Error::Failure("folder_too_large"));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

pub(crate) fn roots(dir: &File) -> Result<Vec<String>> {
    Ok(items(dir, book)?
        .into_iter()
        .filter_map(|(name, kind)| (name != "inbox" && kind == FileType::Directory).then_some(name))
        .collect())
}

pub(crate) fn walk(dir: &File, prefix: &str, all: &mut BTreeMap<String, String>) -> Result<()> {
    walk_for(dir, prefix, book, all)
}

pub(crate) fn walk_for(dir: &File, prefix: &str, wanted: Wanted, all: &mut BTreeMap<String, String>) -> Result<()> {
    if prefix.len() > 2048 || prefix.matches('/').count() > 32 {
        return Err(INVALID);
    }
    for (name, kind) in items(dir, wanted)? {
        let path = format!("{prefix}{name}");
        if kind == FileType::Directory {
            walk_for(&directory(dir, &name)?, &format!("{path}/"), wanted, all)?;
        } else {
            let f = open_one(dir, &name, wanted)?;
            all.insert(path, stamp(&f.metadata().map_err(|_| OFFLINE)?));
            if all.len() > 250_000 {
                return Err(Error::Failure("folder_too_large"));
            }
        }
    }
    Ok(())
}

fn intake(path: &Path) -> Result<File> {
    let dir = root(path)?;
    directory(&dir, "inbox")
}

pub(crate) fn inbox(path: &Path) -> Result<Vec<Incoming>> {
    let dir = intake(path)?;
    let mut out = Vec::new();
    for (name, kind) in items(&dir, book)? {
        if kind == FileType::RegularFile {
            let meta = open(&dir, &name)?.metadata().map_err(|_| OFFLINE)?;
            out.push(Incoming {
                name,
                stamp: stamp(&meta),
                bytes: meta.len(),
            });
        }
    }
    Ok(out)
}

fn publish(dir: &File, name: &str, bytes: &[u8]) -> Result<()> {
    if !component(name) || !book(name) {
        return Err(INVALID);
    }
    if bytes.is_empty() || bytes.len() > UPLOAD_LIMIT {
        return Err(Error::Failure("invalid_book_size"));
    }
    let dest = anchored(dir);
    let mut tmp = tempfile::NamedTempFile::new_in(&dest).map_err(|_| OFFLINE)?;
    tmp.write_all(bytes).map_err(|_| OFFLINE)?;
    tmp.as_file().sync_all().map_err(|_| OFFLINE)?;
    metadata::inspect(tmp.as_file(), name)?;
    tmp.persist_noclobber(dest.join(name)).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            Error::Failure("file_exists")
        } else {
            OFFLINE
        }
    })?;
    dir.sync_all().map_err(|_| OFFLINE)
}

pub(crate) fn upload(path: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    publish(&intake(path)?, name, bytes)
}

pub(crate) fn accept(path: &Path, dest: &File, name: &str, expected: &str) -> Result<()> {
    if !component(name) {
        return Err(INVALID);
    }
    let dir = intake(path)?;
    let f = open(&dir, name)?;
    if stamp(&f.metadata().map_err(|_| OFFLINE)?) != expected {
        return Err(CHANGED);
    }
    let mut bytes = Vec::new();
    f.take(u64::try_from(UPLOAD_LIMIT).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| OFFLINE)?;
    if stamp(&open(&dir, name)?.metadata().map_err(|_| OFFLINE)?) != expected {
        return Err(CHANGED);
    }
    publish(dest, name, &bytes)?;
    if stamp(&open(&dir, name)?.metadata().map_err(|_| OFFLINE)?) == expected {
        fs::unlinkat(&dir, name, AtFlags::empty()).map_err(|_| OFFLINE)?;
    }
    Ok(())
}

pub(crate) fn prepare(path: &Path, name: &str) -> Result<()> {
    if !component(name) || name == "inbox" {
        return Err(INVALID);
    }
    if let Err(error) = std::fs::create_dir(path)
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(OFFLINE);
    }
    let dir = root(path)?;
    for child in ["inbox", name] {
        if let Err(error) = fs::mkdirat(&dir, child, Mode::RWXU)
            && error != rustix::io::Errno::EXIST
        {
            return Err(OFFLINE);
        }
        directory(&dir, child)?;
    }
    Ok(())
}

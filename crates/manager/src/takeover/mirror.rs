use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::{FileTypeExt as _, PermissionsExt as _};
use std::path::Path;

use wordperch_manager_api::Problem;
use wordperch_store::DATABASE_FILE;
use wordperch_store::snapshot::file_digest;

use super::old::refused;
use crate::files::{copy_synced, private_folder, remove_file, sync_folder};
use crate::{failed, remove};

const DATABASE: &str = ".sqlite3";
const BESIDE: [&str; 3] = ["-wal", "-shm", "-journal"];
const ONLY_IN_USE: &str = "-shm";
const SHOWN: usize = 20;
pub(super) const PROGRAMS: &str = "data/programs";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    WhileItRuns,
    Stopped,
}

#[derive(Debug, Default)]
pub(crate) struct Survey {
    pub(crate) bytes: u64,
    pub(crate) files: u64,
    pub(crate) database: u64,
    odd: Vec<String>,
}

pub(crate) fn survey(data: &Path) -> Result<Survey, Problem> {
    let mut found = Survey::default();
    look(data, &mut found).map_err(|error| failed("look at the old server's data", &error))?;
    found.database = fs::metadata(data.join("state").join(DATABASE_FILE)).map_or(0, |file| file.len());
    if found.odd.is_empty() {
        return Ok(found);
    }
    let mut problem = refused("The old server's data holds links or special files, which can't be copied safely.");
    problem.details.files = found.odd.into_iter().take(SHOWN).collect();
    Err(problem)
}

fn look(folder: &Path, found: &mut Survey) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            look(&entry.path(), found)?;
        } else if kind.is_file() {
            found.files += 1;
            found.bytes = found
                .bytes
                .saturating_add(entry.metadata().map_or(0, |file| file.len()));
        } else if !kind.is_socket() {
            found.odd.push(entry.path().display().to_string());
        }
    }
    Ok(())
}

pub(crate) fn size(path: &Path) -> io::Result<u64> {
    if !path.is_dir() {
        return Ok(fs::metadata(path)?.len());
    }
    let mut found = Survey::default();
    look(path, &mut found)?;
    Ok(found.bytes)
}

fn is_database(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    let bare = BESIDE.iter().find_map(|end| name.strip_suffix(end)).unwrap_or(&name);
    bare.ends_with(DATABASE)
}

fn unchanged(from: &fs::Metadata, to: &Path) -> bool {
    fs::symlink_metadata(to)
        .is_ok_and(|held| held.is_file() && held.len() == from.len() && held.modified().ok() == from.modified().ok())
}

fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    let before = fs::metadata(from)?;
    remove_file(to)?;
    copy_synced(from, to, before.permissions().mode() & 0o700 | 0o400)?;
    if file_digest(from)? != file_digest(to)? {
        remove_file(to)?;
        return Err(io::Error::other(format!(
            "{} changed while it was copied",
            from.display()
        )));
    }
    fs::File::open(to)?.set_modified(before.modified()?)
}

pub(crate) fn mirror(root: &Path, from: &Path, to: &Path, pass: Pass) -> io::Result<()> {
    private_folder(to)?;
    let mut there = BTreeSet::new();
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (name, source) = (entry.file_name(), entry.path());
        let target = to.join(&name);
        let copied = one(root, &entry, &target, pass);
        match copied {
            Ok(true) => drop(there.insert(name)),
            Ok(false) => {}
            Err(_) if pass == Pass::WhileItRuns => {}
            Err(error) => {
                return Err(io::Error::new(error.kind(), format!("{}: {error}", source.display())));
            }
        }
    }
    if pass == Pass::Stopped {
        for entry in fs::read_dir(to)? {
            let entry = entry?;
            if there.contains(&entry.file_name()) || entry.path() == root.join(PROGRAMS) {
                continue;
            }
            if entry.file_type()?.is_dir() {
                remove::tree(root, &entry.path()).map_err(|problem| io::Error::other(problem.message))?;
            } else {
                remove_file(&entry.path())?;
            }
        }
    }
    sync_folder(to)
}

fn one(root: &Path, entry: &fs::DirEntry, target: &Path, pass: Pass) -> io::Result<bool> {
    let kind = entry.file_type()?;
    if kind.is_dir() {
        mirror(root, &entry.path(), target, pass)?;
        return Ok(true);
    }
    if kind.is_socket() || entry.file_name().to_string_lossy().ends_with(ONLY_IN_USE) {
        return Ok(false);
    }
    if !kind.is_file() {
        return Err(io::Error::other("it isn't a plain file"));
    }
    let database = is_database(&entry.file_name());
    if database && pass == Pass::WhileItRuns {
        return Ok(false);
    }
    if database || !unchanged(&entry.metadata()?, target) {
        copy_file(&entry.path(), target)?;
    }
    Ok(true)
}

pub(crate) fn copy_program(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    if !from.is_dir() {
        return copy_file(from, to);
    }
    private_folder(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy_program(&fs::canonicalize(entry.path())?, &to.join(entry.file_name()))?;
    }
    sync_folder(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_pass_takes_what_changed_and_drops_what_went() {
        let home = tempfile::tempdir().unwrap();
        let (from, to) = (home.path().join("from"), home.path().join("new/to"));
        fs::create_dir_all(from.join("music")).unwrap();
        fs::create_dir_all(home.path().join("new")).unwrap();
        fs::write(from.join("music/song"), "one").unwrap();
        fs::write(from.join("gone"), "gone").unwrap();
        fs::write(from.join("wordperch.sqlite3"), "database").unwrap();
        fs::write(from.join("wordperch.sqlite3-wal"), "log").unwrap();
        fs::write(from.join("wordperch.sqlite3-shm"), "memory").unwrap();
        let root = home.path().join("new");
        mirror(&root, &from, &to, Pass::WhileItRuns).unwrap();
        assert_eq!(fs::read_to_string(to.join("music/song")).unwrap(), "one");
        assert!(
            !to.join("wordperch.sqlite3").exists(),
            "a database in use is never copied file by file"
        );
        fs::create_dir_all(from.join("left")).unwrap();
        fs::write(from.join("music/song"), "another").unwrap();
        fs::remove_file(from.join("gone")).unwrap();
        mirror(&root, &from, &to, Pass::Stopped).unwrap();
        assert_eq!(fs::read_to_string(to.join("music/song")).unwrap(), "another");
        assert!(!to.join("gone").exists());
        assert_eq!(fs::read_to_string(to.join("wordperch.sqlite3-wal")).unwrap(), "log");
        assert!(!to.join("wordperch.sqlite3-shm").exists());
        assert_eq!(
            fs::read_to_string(from.join("wordperch.sqlite3-shm")).unwrap(),
            "memory"
        );
    }

    #[test]
    fn a_link_in_the_data_stops_it_before_anything_is_copied() {
        let home = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("/etc", home.path().join("elsewhere")).unwrap();
        let problem = survey(home.path()).unwrap_err();
        assert_eq!(problem.details.files.len(), 1);
    }
}

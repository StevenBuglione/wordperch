use std::collections::BTreeSet;
use std::fs::{self, DirBuilder, File};
use std::io::{Read as _, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension as _};

use super::{
    MAX_ORIGINAL_BYTES, Manifest, Original, SnapshotError, check, file_digest, filled, is_regular, open_immutable,
};

pub(crate) fn missing_originals<'a>(info: &'a Manifest, assets: &Path) -> Vec<&'a Original> {
    info.originals
        .iter()
        .filter(|original| {
            let path = assets.join("originals").join(format!("{}.epub", original.sha256));
            !(is_regular(&path) && fs::metadata(&path).is_ok_and(|found| found.len() == original.bytes))
        })
        .collect()
}

pub(crate) fn put_back_originals(source: &Path, info: &Manifest, assets: &Path) -> Result<(), SnapshotError> {
    let missing = missing_originals(info, assets);
    if missing.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(assets.join("originals"))?;
    for original in missing {
        let target = original_path(assets, &original.sha256)?;
        let partial = target.with_extension("restoring");
        let copied = copy_bounded(&original_path(source, &original.sha256)?, &partial)
            .and_then(|()| check_original(&partial, &original.sha256))
            .and_then(|_| Ok(File::open(&partial)?.sync_all()?))
            .and_then(|()| Ok(fs::rename(&partial, &target)?));
        if copied.is_err() {
            drop(fs::remove_file(&partial));
        }
        copied?;
    }
    Ok(())
}

pub(super) fn original_digests(database: &Path) -> Result<Vec<String>, SnapshotError> {
    digests_in(&open_immutable(database)?)
}

pub(super) fn digests_in(db: &Connection) -> Result<Vec<String>, SnapshotError> {
    let table = |name: &str| -> Result<bool, SnapshotError> {
        Ok(db
            .query_row(
                "SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?",
                [name],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    };
    let mut digests = BTreeSet::new();
    if table("reading_edition")? {
        let mut read = if table("offline_original")? {
            db.prepare(
                "SELECT source_sha256 FROM reading_edition
                 WHERE source_sha256 NOT IN (SELECT sha256 FROM offline_original WHERE evicted_at IS NOT NULL)",
            )?
        } else {
            db.prepare("SELECT source_sha256 FROM reading_edition")?
        };
        for digest in read.query_map([], |r| r.get::<_, String>(0))? {
            digests.insert(digest?);
        }
    }
    if table("added_library")? {
        let mut added = db.prepare(
            "SELECT f.digest FROM folder_entry f JOIN added_library USING(connection_id) WHERE f.missing_since IS NULL",
        )?;
        for digest in added.query_map([], |r| r.get::<_, String>(0))? {
            digests.insert(digest?);
        }
    }
    Ok(digests.into_iter().collect())
}

pub(super) fn original_path(root: &Path, sha: &str) -> Result<PathBuf, SnapshotError> {
    check(
        sha.len() == 64 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "Invalid edition digest in snapshot.",
    )?;
    let folder = root.join("originals");
    check(
        fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()),
        "The originals directory is missing or is a symlink.",
    )?;
    Ok(folder.join(format!("{sha}.epub")))
}

pub(super) fn check_original(path: &Path, sha: &str) -> Result<u64, SnapshotError> {
    check(is_regular(path), "A referenced original EPUB is missing.")?;
    let size = fs::metadata(path)?.len();
    check(
        (1..=MAX_ORIGINAL_BYTES).contains(&size) && file_digest(path)? == sha,
        "A referenced original EPUB does not match its edition digest.",
    )?;
    Ok(size)
}

pub(super) fn copy_originals(
    database: &Path,
    source: &Path,
    earlier: Option<&Path>,
    staging: &Path,
    copied: &mut dyn FnMut(u64) -> bool,
) -> Result<Vec<Original>, SnapshotError> {
    let folder = staging.join("originals");
    DirBuilder::new().mode(0o700).create(&folder)?;
    let mut originals = Vec::new();
    for (index, sha) in original_digests(database)?.into_iter().enumerate() {
        let target = folder.join(format!("{sha}.epub"));
        let linked = earlier.and_then(|earlier| link_original(earlier, &sha, &target));
        let bytes = match linked {
            Some(bytes) => bytes,
            None => copy_original(source, &sha, &target)?,
        };
        originals.push(Original { bytes, sha256: sha });
        if !copied(u64::try_from(index).unwrap_or(u64::MAX) + 1) {
            return Err(SnapshotError::Stopped);
        }
    }
    Ok(originals)
}

fn link_original(earlier: &Path, sha: &str, target: &Path) -> Option<u64> {
    let held = original_path(earlier, sha).ok().filter(|path| is_regular(path))?;
    fs::hard_link(held, target).ok()?;
    let checked = check_original(target, sha).ok();
    if checked.is_none() {
        drop(fs::remove_file(target));
    }
    checked
}

fn copy_original(source: &Path, sha: &str, target: &Path) -> Result<u64, SnapshotError> {
    let from = original_path(source, sha)?;
    check(
        is_regular(&from) && (1..=MAX_ORIGINAL_BYTES).contains(&fs::metadata(&from)?.len()),
        "A referenced original EPUB is missing or too large.",
    )?;
    copy_bounded(&from, target)?;
    fs::set_permissions(target, fs::Permissions::from_mode(0o600))?;
    check_original(target, sha)
}

fn copy_bounded(from: &Path, to: &Path) -> Result<(), SnapshotError> {
    let mut input = File::open(from)?;
    let mut output = File::create(to)?;
    let mut buffer = vec![0u8; 32 * 1024];
    let mut total = 0u64;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        total += u64::try_from(count).unwrap_or(u64::MAX);
        check(
            total <= MAX_ORIGINAL_BYTES,
            "A referenced original EPUB grew during the snapshot.",
        )?;
        output.write_all(filled(&buffer, count)?)?;
    }
    output.flush()?;
    Ok(())
}

use std::collections::BTreeSet;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use wordperch_backup_storage_api::{FOLDER, Fetched, Found, Problem, Set, Storage, Watch};
use wordperch_crypto::copies::{RecoveryKey, SetKey, sealed_size};
use wordperch_store::DATABASE_FILE;
use wordperch_store::snapshot::{self, MANIFEST_FILE};

use super::layout::{self, Held};
use super::patient::{Pace, Patient};
use super::pull::to_file;
use super::record::{self, Record, book_name};
use super::{Tally, apart, sealing};

const STAGING: &str = ".wordperch-copy-";
const SPARE: u64 = 256 * 1024 * 1024;

fn set(key: &RecoveryKey, id: &str) -> Result<Set, Problem> {
    Ok(Set {
        key: SetKey::new(key, id).map_err(|error| sealing(&error))?,
        id: id.to_owned(),
    })
}

pub async fn find(storage: &dyn Storage, key: &RecoveryKey, pace: Pace) -> Result<Vec<Found>, Problem> {
    let storage = &Patient::new(storage, pace);
    let held = Held::new(storage.all(FOLDER).await?);
    let sets: BTreeSet<&str> = held.files().filter_map(|file| layout::set_of(&file.name)).collect();
    let (mut found, mut newer) = (Vec::new(), false);
    for id in sets {
        let set = set(key, id)?;
        for copy in held.records(id) {
            let record = match record::read(storage, &set, &copy, &held).await {
                Ok(record) => record,
                Err(Problem::NewerCopy) => {
                    newer = true;
                    continue;
                }
                Err(Problem::Changed) => continue,
                Err(problem) => return Err(problem),
            };
            found.push(Found {
                complete: record.complete(&set, &copy, &held),
                number: record.number,
                made_at: record.made_at,
                bytes: record.bytes(),
                books: record.backup.originals.len(),
                copy: format!("{id}/{copy}"),
            });
        }
    }
    if found.is_empty() {
        return Err(if newer { Problem::NewerCopy } else { Problem::NoCopies });
    }
    found.sort_by_key(|copy| std::cmp::Reverse((copy.number, copy.made_at)));
    Ok(found)
}

pub fn clear(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(STAGING);
        if ours && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            drop(fs::remove_dir_all(entry.path()));
        }
    }
}

fn staged(folder: &Path, copy: &str, needed: u64) -> Result<PathBuf, Problem> {
    let staging = folder.join(format!("{STAGING}{copy}"));
    let made = || {
        fs::create_dir_all(folder)?;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
        if fs::symlink_metadata(&staging).is_ok() {
            fs::remove_dir_all(&staging)?;
        }
        DirBuilder::new().mode(0o700).create(&staging)?;
        DirBuilder::new().mode(0o700).create(staging.join("originals"))
    };
    made().map_err(|_| Problem::NotWritten)?;
    if snapshot::free_space(folder).is_ok_and(|free| free < needed.saturating_add(SPARE)) {
        drop(fs::remove_dir_all(&staging));
        return Err(Problem::NoSpaceHere);
    }
    Ok(staging)
}

async fn filled(
    storage: &Patient<'_>,
    set: &Set,
    copy: &str,
    record: &Record,
    staging: &Path,
    tally: &Tally<'_>,
) -> Result<(), Problem> {
    let name = layout::database(&set.id, copy);
    let file = staging.join(DATABASE_FILE);
    let pulled = to_file(storage, &set.key, &name, record.database.size, &file, tally).await?;
    if pulled.identity != record.database.identity || pulled.sha256 != record.backup.sha256 {
        return Err(Problem::Changed);
    }
    for original in &record.backup.originals {
        let hex = |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        if original.sha256.len() != 64 || !original.sha256.bytes().all(hex) {
            return Err(Problem::Changed);
        }
        let name = book_name(set, &original.sha256)?;
        let file = staging.join("originals").join(format!("{}.epub", original.sha256));
        let pulled = to_file(storage, &set.key, &name, sealed_size(original.bytes), &file, tally).await?;
        if pulled.sha256 != original.sha256 {
            return Err(Problem::Changed);
        }
    }
    let (staging, manifest) = (staging.to_owned(), record.backup.to_text());
    let verified = apart(move || {
        let path = staging.join(MANIFEST_FILE);
        fs::write(&path, manifest).map_err(|_| Problem::NotWritten)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|_| Problem::NotWritten)?;
        Ok(snapshot::verify(&staging))
    })
    .await?;
    verified.map(drop).map_err(|error| {
        tracing::warn!(%error, "A copy from the backup storage isn't a good backup");
        Problem::Changed
    })
}

pub async fn fetch(
    storage: &dyn Storage,
    key: &RecoveryKey,
    copy: &str,
    folder: &Path,
    watch: &dyn Watch,
    pace: Pace,
) -> Result<Fetched, Problem> {
    let fetched = brought(&Patient::new(storage, pace), key, copy, folder, watch).await;
    fetched.map_err(|problem| {
        if problem == Problem::Changed {
            Problem::Damaged
        } else {
            problem
        }
    })
}

async fn brought(
    storage: &Patient<'_>,
    key: &RecoveryKey,
    copy: &str,
    folder: &Path,
    watch: &dyn Watch,
) -> Result<Fetched, Problem> {
    let (id, copy) = copy
        .split_once('/')
        .filter(|(id, copy)| layout::is_id(id) && layout::is_id(copy))
        .ok_or(Problem::NoCopies)?;
    let set = set(key, id)?;
    let held = Held::new(storage.all(&layout::folder(id)).await?);
    let record = record::read(storage, &set, copy, &held).await?;
    if !record.complete(&set, copy, &held) {
        return Err(Problem::Changed);
    }
    let keyset = record.keyset()?;
    let (home, name, needed) = (folder.to_owned(), copy.to_owned(), record.bytes());
    let staging = apart(move || staged(&home, &name, needed)).await?;
    let total = record
        .backup
        .originals
        .iter()
        .fold(record.database.size, |total, original| {
            total.saturating_add(sealed_size(original.bytes))
        });
    let tally = Tally::new(watch, total);
    if let Err(problem) = filled(storage, &set, copy, &record, &staging, &tally).await {
        let _ = apart(move || fs::remove_dir_all(&staging).map_err(|_| Problem::NotWritten)).await;
        return Err(problem);
    }
    Ok(Fetched {
        folder: staging,
        made_at: record.made_at,
        keyset,
    })
}

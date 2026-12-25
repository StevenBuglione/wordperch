#[cfg(test)]
mod decisions;
mod originals;
mod reset;

use std::fs::{self, DirBuilder, File};
use std::io::{self, Read as _};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::{SchemaError, StoreError};
use crate::history;
use crate::migration::Migration;
use crate::store::{DATABASE_FILE, Store};

use originals::{check_original, copy_originals, digests_in, original_digests, original_path};
pub(crate) use originals::{missing_originals, put_back_originals};
pub(crate) use reset::{ADDED_TODAY, KEPT_TODAY};
use reset::{leave_out, reset};

pub const MANIFEST_FILE: &str = "manifest.json";
pub const STAGING_PREFIX: &str = ".wordperch-snapshot-";

pub const MAX_ORIGINAL_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: i32,
    pub schema: i32,
    pub sha256: String,
    pub bytes: u64,
    pub captured_at: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub originals: Vec<Original>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Original {
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    #[error("the snapshot could not be written: {0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    Check(&'static str),
    #[error("SQLite failed: {0}")]
    Sqlite(String),
    #[error(transparent)]
    Schema(#[from] SchemaError),
    #[error("the snapshot was stopped")]
    Stopped,
}

impl From<rusqlite::Error> for SnapshotError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error.to_string())
    }
}

impl From<StoreError> for SnapshotError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Schema(error) => Self::Schema(error),
            error @ (StoreError::Busy(_)
            | StoreError::Open { .. }
            | StoreError::Sqlite(_)
            | StoreError::Backup { .. }) => Self::Sqlite(error.to_string()),
        }
    }
}

fn check(ok: bool, message: &'static str) -> Result<(), SnapshotError> {
    if ok { Ok(()) } else { Err(SnapshotError::Check(message)) }
}

impl Manifest {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "{{\n    \"format\": {},\n    \"schema\": {},\n    \"sha256\": {},\n    \"bytes\": {},\n    \"capturedAt\": {}",
            self.format,
            self.schema,
            quoted(&self.sha256),
            self.bytes,
            quoted(&self.captured_at)
        );
        if !self.originals.is_empty() {
            let items: Vec<String> = self
                .originals
                .iter()
                .map(|o| {
                    format!(
                        "        {{\n            \"sha256\": {},\n            \"bytes\": {}\n        }}",
                        quoted(&o.sha256),
                        o.bytes
                    )
                })
                .collect();
            text.push_str(",\n    \"originals\": [\n");
            text.push_str(&items.join(",\n"));
            text.push_str("\n    ]");
        }
        text.push_str("\n}\n");
        text
    }

    pub fn to_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn parse(text: &str) -> Result<Self, SnapshotError> {
        serde_json::from_str(text).map_err(|_| SnapshotError::Check("Invalid database backup manifest."))
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Sources<'a> {
    pub assets: Option<&'a Path>,
    pub earlier: Option<&'a Path>,
}

pub fn write(
    store: &Store,
    destination: &Path,
    assets: Option<&Path>,
    step: &mut dyn FnMut(u64, u64) -> bool,
    captured_at: &dyn Fn() -> String,
) -> Result<Manifest, SnapshotError> {
    let sources = Sources { assets, earlier: None };
    write_from(store, destination, sources, step, captured_at)
}

pub fn write_from(
    store: &Store,
    destination: &Path,
    Sources { assets, earlier }: Sources<'_>,
    step: &mut dyn FnMut(u64, u64) -> bool,
    captured_at: &dyn Fn() -> String,
) -> Result<Manifest, SnapshotError> {
    publish(destination, |staging| {
        let file = staging.join(DATABASE_FILE);
        store.backup(&file)?;
        leave_out(&file)?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600))?;
        let count = match assets {
            Some(_) => u64::try_from(original_digests(&file)?.len()).unwrap_or(u64::MAX),
            None => 0,
        };
        if !step(1, 1 + count) {
            return Err(SnapshotError::Stopped);
        }
        let originals = match assets {
            Some(assets) => copy_originals(&file, assets, earlier, staging, &mut |copied| {
                step(1 + copied, 1 + count)
            })?,
            None => Vec::new(),
        };
        let schema = inspect(&file)?;
        let manifest = Manifest {
            format: if assets.is_some() { 2 } else { 1 },
            schema,
            sha256: file_digest(&file)?,
            bytes: fs::metadata(&file)?.len(),
            captured_at: captured_at(),
            originals,
        };
        let path = staging.join(MANIFEST_FILE);
        fs::write(&path, manifest.to_text())?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        Ok(manifest)
    })
}

pub fn space_needed(store: &Store, Sources { assets, earlier }: Sources<'_>) -> Result<u64, SnapshotError> {
    let (database, digests) = store.read(|db| {
        let pages: i64 = db.query_row("PRAGMA page_count", [], |r| r.get(0))?;
        let size: i64 = db.query_row("PRAGMA page_size", [], |r| r.get(0))?;
        let bytes = u64::try_from(pages.saturating_mul(size)).unwrap_or(0);
        Ok::<_, SnapshotError>((bytes, digests_in(db)?))
    })?;
    let Some(assets) = assets else {
        return Ok(database);
    };
    let new = digests
        .iter()
        .filter(|sha| !earlier.is_some_and(|folder| is_regular(&folder.join("originals").join(format!("{sha}.epub")))));
    Ok(new.fold(database, |total, sha| {
        let path = assets.join("originals").join(format!("{sha}.epub"));
        total.saturating_add(fs::metadata(path).map_or(0, |found| found.len()))
    }))
}

pub fn free_space(folder: &Path) -> io::Result<u64> {
    let found = rustix::fs::statvfs(folder)?;
    Ok(found.f_bavail.saturating_mul(found.f_frsize))
}

pub fn read_manifest(source: &Path) -> Result<Manifest, SnapshotError> {
    let file = source.join(DATABASE_FILE);
    let manifest = source.join(MANIFEST_FILE);
    check(
        is_regular(&file) && is_regular(&manifest),
        "The snapshot must contain a regular database and manifest.",
    )?;
    check(
        (1..=4_000_000).contains(&fs::metadata(&manifest)?.len()),
        "Invalid database backup manifest size.",
    )?;
    Manifest::parse(&fs::read_to_string(&manifest)?)
}

pub fn verify(source: &Path) -> Result<Manifest, SnapshotError> {
    let info = read_manifest(source)?;
    let file = source.join(DATABASE_FILE);
    let size = fs::metadata(&file)?.len();
    check(
        (1..=2).contains(&info.format) && info.bytes > 0 && info.bytes == size && info.sha256 == file_digest(&file)?,
        "The database snapshot does not match its checksum manifest.",
    )?;
    check(
        info.schema == inspect(&file)?,
        "The database snapshot has a different migration history.",
    )?;
    if info.format == 2 {
        let named: Vec<&str> = info.originals.iter().map(|o| o.sha256.as_str()).collect();
        check(
            named == original_digests(&file)?,
            "The copied originals do not match the captured editions.",
        )?;
        for original in &info.originals {
            check(
                check_original(&original_path(source, &original.sha256)?, &original.sha256)? == original.bytes,
                "An original EPUB does not match its snapshot length.",
            )?;
        }
    } else {
        check(info.originals.is_empty(), "Invalid SQLite-only snapshot.")?;
    }
    Ok(info)
}

pub fn restore(source: &Path, destination: &Path, migrations: &[Migration]) -> Result<Manifest, SnapshotError> {
    let info = verify(source)?;
    publish(destination, |staging| {
        let file = staging.join(DATABASE_FILE);
        copy_database(source, &info, &file)?;
        if info.format == 2 {
            check(
                copy_originals(&file, source, None, staging, &mut |_| true)? == info.originals,
                "An EPUB changed during restore.",
            )?;
        }
        settle_database(&file, migrations)?;
        Ok(info.clone())
    })
}

pub(crate) fn copy_database(source: &Path, info: &Manifest, file: &Path) -> Result<(), SnapshotError> {
    copy_new(&source.join(DATABASE_FILE), file)?;
    fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
    check(
        file_digest(file)? == info.sha256,
        "The database snapshot changed during restore.",
    )
}

pub(crate) fn settle_database(file: &Path, migrations: &[Migration]) -> Result<(), SnapshotError> {
    let rows = history::history(&open_immutable(file)?)?.unwrap_or_default();
    history::openable(&rows, migrations)?;
    reset(file)?;
    inspect(file)?;
    Ok(())
}

fn copy_new(from: &Path, to: &Path) -> Result<(), SnapshotError> {
    let mut input = File::open(from)?;
    let mut output = fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    io::copy(&mut input, &mut output)?;
    Ok(())
}

pub fn inspect(path: &Path) -> Result<i32, SnapshotError> {
    let db = open_immutable(path)?;
    let integrity: Vec<String> = db
        .prepare("PRAGMA integrity_check")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    check(integrity == ["ok"], "SQLite integrity check failed.")?;
    let broken = db.prepare("PRAGMA foreign_key_check")?.query([])?.next()?.is_some();
    check(!broken, "SQLite foreign key check failed.")?;
    let version: Option<i32> = db
        .query_row(
            "SELECT CAST(version AS INTEGER) FROM flyway_schema_history WHERE success=1 ORDER BY installed_rank DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    version.ok_or(SnapshotError::Check("The snapshot has no WordPerch migrations."))
}

pub(crate) fn open_immutable(path: &Path) -> Result<Connection, SnapshotError> {
    let absolute = std::path::absolute(path)?;
    let mut uri = String::from("file:");
    for c in absolute.to_string_lossy().chars() {
        match c {
            '%' => uri.push_str("%25"),
            '?' => uri.push_str("%3f"),
            '#' => uri.push_str("%23"),
            c => uri.push(c),
        }
    }
    uri.push_str("?mode=ro&immutable=1");
    Ok(Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?)
}

pub(crate) fn is_regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

pub fn file_digest(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        sha.update(filled(&buffer, count)?);
    }
    Ok(wordperch_crypto::tokens::to_hex(&sha.finalize()))
}

fn filled(buffer: &[u8], count: usize) -> io::Result<&[u8]> {
    buffer.get(..count).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "a read reported more bytes than its buffer holds",
        )
    })
}

pub(crate) fn publish<T>(
    destination: &Path,
    action: impl FnOnce(&Path) -> Result<T, SnapshotError>,
) -> Result<T, SnapshotError> {
    let destination = if destination.as_os_str().is_empty() {
        Path::new(".")
    } else {
        destination
    };
    let target = crate::migrate::normalized(&std::path::absolute(destination)?);
    check(
        fs::symlink_metadata(&target).is_err(),
        "Choose a new destination directory.",
    )?;
    let parent = target
        .parent()
        .ok_or(SnapshotError::Check("Choose a new destination directory."))?;
    let staging = staging_folder(parent)?;
    let result = action(&staging).and_then(|value| {
        DirBuilder::new().mode(0o700).create(&target)?;
        if let Err(error) = fs::rename(&staging, &target) {
            drop(fs::remove_dir(&target));
            return Err(error.into());
        }
        Ok(value)
    });
    if fs::symlink_metadata(&staging).is_ok() {
        let removed = fs::remove_dir_all(&staging);
        if result.is_ok() {
            removed?;
        }
    }
    result
}

fn staging_folder(parent: &Path) -> Result<PathBuf, SnapshotError> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    for attempt in 0..1_000u128 {
        let number = (seed ^ (u128::from(std::process::id()) << 64)).wrapping_add(attempt * 7_919) % 10u128.pow(19);
        let path = parent.join(format!("{STAGING_PREFIX}{number}"));
        match DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free staging folder").into())
}

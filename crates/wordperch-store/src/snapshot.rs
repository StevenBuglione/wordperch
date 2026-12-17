//! Verified snapshots of the database and the originals (Kotlin `ops/DatabaseBackup.kt`): the folder `backup
//! create-with-originals` and a backup job write, and `backup verify` and `backup restore` read.
//!
//! A snapshot is a folder holding `wordperch.sqlite3`, `originals/<sha256>.epub` for each original the database's
//! editions name (format 2), and `manifest.json`. It is staged in a hidden folder beside its destination and moved
//! into place in one step, so a snapshot that stopped partway leaves only that staging folder. Every check is
//! Kotlin's, in its order, and the manifest's bytes are what Kotlin writes (`tests/fixtures/store/backup-manifest-*`),
//! so the Kotlin server's `backup verify` and `backup restore` accept a snapshot written here.

use std::fs::{self, DirBuilder, File};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension as _};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use crate::store::{DATABASE_FILE, Store};

/// The snapshot's manifest file.
pub const MANIFEST_FILE: &str = "manifest.json";
/// The staging folders a snapshot is written in start with this, beside the destination.
pub const STAGING_PREFIX: &str = ".wordperch-snapshot-";
/// A digest's lowercase hex digits.
const HEX: &[u8; 16] = b"0123456789abcdef";

/// The largest original a snapshot copies (Kotlin's `MAX_ORIGINAL_BYTES`). A larger one, such as a comic of up to
/// 2 GiB, fails the snapshot, in both servers.
pub const MAX_ORIGINAL_BYTES: u64 = 512 * 1024 * 1024;

/// What a snapshot holds (`DatabaseBackupManifest`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// 1: the database alone; 2: with the originals.
    pub format: i32,
    /// The newest migration that succeeded, as a number.
    pub schema: i32,
    pub sha256: String,
    pub bytes: u64,
    /// When it was taken, as Java's `Instant.toString()` writes it.
    pub captured_at: String,
    #[serde(default)]
    pub originals: Vec<Original>,
}

/// One original in a snapshot (`OriginalBackup`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Original {
    pub sha256: String,
    pub bytes: u64,
}

/// Why a snapshot failed, as Kotlin's exceptions tell them apart.
#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    /// The file system failed (an `IOException`).
    #[error("the snapshot could not be written: {0}")]
    Io(#[from] io::Error),
    /// A check failed (an `IllegalArgumentException` from `require`): a missing or changed original, or a copy
    /// that doesn't match its manifest.
    #[error("{0}")]
    Check(&'static str),
    /// SQLite failed (an `SQLException`).
    #[error("SQLite failed: {0}")]
    Sqlite(String),
    /// The caller stopped it between steps.
    #[error("the snapshot was stopped")]
    Stopped,
}

impl From<rusqlite::Error> for SnapshotError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error.to_string())
    }
}

impl From<crate::StoreError> for SnapshotError {
    fn from(error: crate::StoreError) -> Self {
        Self::Sqlite(error.to_string())
    }
}

fn check(ok: bool, message: &'static str) -> Result<(), SnapshotError> {
    if ok { Ok(()) } else { Err(SnapshotError::Check(message)) }
}

impl Manifest {
    /// The manifest as Kotlin's `Json { prettyPrint = true }` writes it, with its final line break. `originals` is
    /// left out when empty, as a default value is.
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

    /// A manifest as `backup verify` reads it: every field Kotlin's has, and no other.
    pub fn parse(text: &str) -> Result<Self, SnapshotError> {
        serde_json::from_str(text).map_err(|_| SnapshotError::Check("Invalid database backup manifest."))
    }
}

/// A JSON string as kotlinx writes it.
fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// Writes a verified snapshot to `destination`, with the originals from `assets` (format 2) when given.
/// `step(done, total)` hears each step done: the database, then each original. It returns false to stop, and then
/// nothing is left at `destination`. `captured_at` is the time to record, as Java's `Instant.toString()` writes it.
pub fn write(
    store: &Store,
    destination: &Path,
    assets: Option<&Path>,
    step: &mut dyn FnMut(u64, u64) -> bool,
    captured_at: &dyn Fn() -> String,
) -> Result<Manifest, SnapshotError> {
    publish(destination, |staging| {
        let file = staging.join(DATABASE_FILE);
        store.backup(&file)?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600))?;
        let count = match assets {
            Some(_) => original_digests(&file)?.len() as u64,
            None => 0,
        };
        if !step(1, 1 + count) {
            return Err(SnapshotError::Stopped);
        }
        let originals = match assets {
            Some(assets) => copy_originals(&file, assets, staging, &mut |copied| step(1 + copied, 1 + count))?,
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

/// Checks the snapshot in `source` as `backup verify` does, and returns its manifest.
pub fn verify(source: &Path) -> Result<Manifest, SnapshotError> {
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
    let info = Manifest::parse(&fs::read_to_string(&manifest)?)?;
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

/// Kotlin's `inspectDatabase`: SQLite's integrity and foreign-key checks pass, and the newest migration that
/// succeeded, as a number. The copy is opened read-only and immutable, so nothing is written beside it.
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

/// `jdbc:sqlite:<uri>?mode=ro&immutable=1`.
fn open_immutable(path: &Path) -> Result<Connection, SnapshotError> {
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

/// The originals the database's editions name, in order, less those evicted under the owner's cap.
fn original_digests(database: &Path) -> Result<Vec<String>, SnapshotError> {
    let db = open_immutable(database)?;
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
    if !table("reading_edition")? {
        return Ok(Vec::new());
    }
    let kept = if table("offline_original")? {
        " WHERE source_sha256 NOT IN (SELECT sha256 FROM offline_original WHERE evicted_at IS NOT NULL)"
    } else {
        ""
    };
    let digests = db
        .prepare(&format!(
            "SELECT DISTINCT source_sha256 FROM reading_edition{kept} ORDER BY source_sha256"
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(digests)
}

fn original_path(root: &Path, sha: &str) -> Result<PathBuf, SnapshotError> {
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

fn is_regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

fn check_original(path: &Path, sha: &str) -> Result<u64, SnapshotError> {
    check(is_regular(path), "A referenced original EPUB is missing.")?;
    let size = fs::metadata(path)?.len();
    check(
        (1..=MAX_ORIGINAL_BYTES).contains(&size) && file_digest(path)? == sha,
        "A referenced original EPUB does not match its edition digest.",
    )?;
    Ok(size)
}

/// Copies each original the database names from `source/originals` to `staging/originals`, checking each copy.
fn copy_originals(
    database: &Path,
    source: &Path,
    staging: &Path,
    copied: &mut dyn FnMut(u64) -> bool,
) -> Result<Vec<Original>, SnapshotError> {
    let folder = staging.join("originals");
    DirBuilder::new().mode(0o700).create(&folder)?;
    let mut originals = Vec::new();
    for (index, sha) in original_digests(database)?.into_iter().enumerate() {
        let from = original_path(source, &sha)?;
        let target = folder.join(format!("{sha}.epub"));
        check(
            is_regular(&from) && (1..=MAX_ORIGINAL_BYTES).contains(&fs::metadata(&from)?.len()),
            "A referenced original EPUB is missing or too large.",
        )?;
        copy_bounded(&from, &target)?;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600))?;
        originals.push(Original {
            bytes: check_original(&target, &sha)?,
            sha256: sha,
        });
        if !copied(index as u64 + 1) {
            return Err(SnapshotError::Stopped);
        }
    }
    Ok(originals)
}

/// Copies `from` to `to` in 32 KiB pieces, refusing an original that grows past the limit while it is read.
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
        total += count as u64;
        check(
            total <= MAX_ORIGINAL_BYTES,
            "A referenced original EPUB grew during the snapshot.",
        )?;
        output.write_all(&buffer[..count])?;
    }
    output.flush()?;
    Ok(())
}

/// A file's SHA-256 in lower-case hex.
pub fn file_digest(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        sha.update(&buffer[..count]);
    }
    Ok(sha
        .finalize()
        .iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]])
        .map(char::from)
        .collect())
}

/// Runs `action` in a new staging folder beside `destination` and moves it there once it succeeds; the staging
/// folder is removed whatever happens (Kotlin's `publishDirectory`).
fn publish<T>(destination: &Path, action: impl FnOnce(&Path) -> Result<T, SnapshotError>) -> Result<T, SnapshotError> {
    let target = std::path::absolute(destination)?;
    check(
        fs::symlink_metadata(&target).is_err(),
        "Choose a new destination directory.",
    )?;
    let parent = target
        .parent()
        .ok_or(SnapshotError::Check("Choose a new destination directory."))?;
    let staging = staging_folder(parent)?;
    let result = action(&staging).and_then(|value| {
        // The empty directory reserves the name against another writer; the staging folder then replaces it.
        DirBuilder::new().mode(0o700).create(&target)?;
        if let Err(error) = fs::rename(&staging, &target) {
            let _ = fs::remove_dir(&target);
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

/// A new, owner-only folder named `.wordperch-snapshot-<number>` in `parent` (`Files.createTempDirectory`).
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

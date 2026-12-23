use std::fs::{self, DirBuilder, File};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::{SchemaError, StoreError};
use crate::history;
use crate::migration::Migration;
use crate::store::{DATABASE_FILE, Store};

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
            Some(_) => u64::try_from(original_digests(&file)?.len()).unwrap_or(u64::MAX),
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

pub fn restore(source: &Path, destination: &Path, migrations: &[Migration]) -> Result<Manifest, SnapshotError> {
    let info = verify(source)?;
    publish(destination, |staging| {
        let file = staging.join(DATABASE_FILE);
        copy_new(&source.join(DATABASE_FILE), &file)?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600))?;
        check(
            file_digest(&file)? == info.sha256,
            "The database snapshot changed during restore.",
        )?;
        if info.format == 2 {
            check(
                copy_originals(&file, source, staging, &mut |_| true)? == info.originals,
                "An EPUB changed during restore.",
            )?;
        }
        let rows = history::history(&open_immutable(&file)?)?.unwrap_or_default();
        history::newer(&rows, migrations)?;
        reset(&file)?;
        inspect(&file)?;
        Ok(info.clone())
    })
}

fn reset(file: &Path) -> Result<(), SnapshotError> {
    let mut db = Connection::open(file)?;
    let tx = db.transaction()?;
    tx.execute_batch("PRAGMA defer_foreign_keys=ON")?;
    let table = |name: &str| -> rusqlite::Result<bool> {
        Ok(tx
            .query_row(
                "SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?",
                [name],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    };
    for name in [
        "admin_session_device",
        "admin_approval",
        "admin_trusted_device",
        "admin_account",
        "session_device",
        "admin_session",
        "bootstrap_challenge",
        "library_replacement_review",
        "shared_reading_receipt",
        "shared_reading",
        "voice_bookmark_turn",
        "display_command_receipt",
        "display_reader_session",
        "display_device",
        "display_pairing",
        "reading_evidence_writer",
        "account_session",
        "account_invitation",
        "reader_session",
        "local_provider_grant",
    ] {
        if table(name)? {
            tx.execute(&format!("DELETE FROM {name}"), [])?;
        }
    }
    if table("ai_operation")? {
        tx.execute(
            "UPDATE ai_operation SET state='unknown',finished_at=unixepoch() WHERE finished_at IS NULL",
            [],
        )?;
    }
    if table("ai_card_review")? {
        tx.execute("DELETE FROM ai_card_action", [])?;
        tx.execute("UPDATE ai_card_review SET id=lower(hex(randomblob(16)))", [])?;
    }
    if table("metadata_schedule")? {
        tx.execute(
            "UPDATE metadata_schedule SET paused=1,etag=lower(hex(randomblob(16)))",
            [],
        )?;
        tx.execute(
            "UPDATE metadata_job SET state='blocked',fence=NULL,reason='restored_work_requires_review' \
             WHERE state IN ('queued','running')",
            [],
        )?;
    }
    if table("server_job")? {
        tx.execute("DELETE FROM server_job", [])?;
    }
    if table("study_prompt_job")? {
        tx.execute(
            "UPDATE study_prompt_job SET state='failed',fence=NULL,reason='restored_work_requires_review' \
             WHERE state IN ('queued','running')",
            [],
        )?;
    }
    tx.commit()?;
    db.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(()))?;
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

pub(crate) fn is_regular(path: &Path) -> bool {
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
        if !copied(u64::try_from(index).unwrap_or(u64::MAX) + 1) {
            return Err(SnapshotError::Stopped);
        }
    }
    Ok(originals)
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

fn publish<T>(destination: &Path, action: impl FnOnce(&Path) -> Result<T, SnapshotError>) -> Result<T, SnapshotError> {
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

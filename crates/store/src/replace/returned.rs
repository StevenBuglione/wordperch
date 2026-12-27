use std::fs;
use std::io;
use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags};

use super::{Access, BESIDE, RestoreError, carry, remove_if_present, single_file, sync_folder};
use crate::error::StoreError;
use crate::history;
use crate::migrate::SchemaLock;
use crate::migration::SchemaVersion;
use crate::snapshot::{self, SnapshotError};
use crate::store::{DATABASE_FILE, UPGRADE_COPY};
use crate::writes::{Brought, WritesError, Written, bring_back};

pub fn applied(state: &Path) -> Result<Option<SchemaVersion>, StoreError> {
    let file = state.join(DATABASE_FILE);
    if !file.exists() {
        return Ok(None);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(file, flags)?;
    db.busy_timeout(crate::store::BUSY_TIMEOUT)?;
    history::newest(&history::history(&db)?.unwrap_or_default())
}

pub fn prepare_return(
    state: &Path,
    assets: &Path,
    snapshot: &Path,
    destination: &Path,
    access: Access,
) -> Result<super::Effects, RestoreError> {
    let info = snapshot::verify(snapshot)?;
    snapshot::put_back_originals(snapshot, &info, assets)?;
    snapshot::publish(destination, |staging| {
        let file = staging.join(DATABASE_FILE);
        snapshot::copy_database(snapshot, &info, &file)?;
        let kept = carry::today(&state.join(DATABASE_FILE), &file, access)?;
        single_file(&file).map_err(|error| SnapshotError::Io(io::Error::other(error.to_string())))?;
        snapshot::inspect(&file)?;
        Ok(kept)
    })
    .map_err(RestoreError::from)
}

pub const WITHOUT_WRITES: &str = "older.sqlite3";

#[derive(Debug)]
pub struct WentBack {
    pub access_kept: bool,
    pub tvs_signed_out: usize,
    pub writes: Result<Brought, WritesError>,
}

pub fn prepare_going_back(
    state: &Path,
    assets: &Path,
    snapshot: &Path,
    destination: &Path,
    file: &Path,
    at: &dyn Fn() -> String,
) -> Result<WentBack, RestoreError> {
    let info = snapshot::verify(snapshot)?;
    snapshot::put_back_originals(snapshot, &info, assets)?;
    let live = state.join(DATABASE_FILE);
    let settle = |file: &Path| -> Result<(), SnapshotError> {
        single_file(file).map_err(|error| SnapshotError::Io(io::Error::other(error.to_string())))?;
        snapshot::inspect(file).map(drop)
    };
    snapshot::publish(destination, |staging| {
        let ready = staging.join(DATABASE_FILE);
        let untouched = staging.join(WITHOUT_WRITES);
        snapshot::copy_database(snapshot, &info, &ready)?;
        let effects = carry::today(&live, &ready, Access::AsToday)?;
        settle(&ready)?;
        fs::copy(&ready, &untouched)?;
        fs::File::open(&untouched)?.sync_all()?;
        let scratch = staging.join("before");
        let written = Written {
            live: &live,
            snapshot: &snapshot.join(DATABASE_FILE),
            scratch: &scratch,
            file,
            at,
        };
        let writes = bring_back(&written, &ready).and_then(|brought| {
            settle(&ready)?;
            Ok(brought)
        });
        if scratch.exists() {
            fs::remove_dir_all(&scratch)?;
        }
        if writes.is_err() {
            for beside in BESIDE {
                remove_if_present(&staging.join(format!("{DATABASE_FILE}{beside}")))?;
            }
            fs::copy(&untouched, &ready)?;
            settle(&ready)?;
        }
        Ok(WentBack {
            access_kept: effects.access_kept,
            tvs_signed_out: effects.tvs_signed_out,
            writes,
        })
    })
    .map_err(RestoreError::from)
}

fn damaged(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

pub fn exchange(state: &Path, prepared: &Path, kept: &Path) -> Result<(), RestoreError> {
    let _lock = SchemaLock::take(state)?;
    let live = state.join(DATABASE_FILE);
    single_file(prepared)?;
    snapshot::inspect(prepared)?;
    let whole = match single_file(&live) {
        Ok(()) => true,
        Err(RestoreError::Sqlite(error)) if damaged(&error) => false,
        Err(error) => return Err(error),
    };
    remove_if_present(&kept.join(DATABASE_FILE))?;
    fs::hard_link(&live, kept.join(DATABASE_FILE))?;
    for suffix in BESIDE {
        let beside = state.join(format!("{DATABASE_FILE}{suffix}"));
        if !whole && beside.exists() {
            fs::copy(&beside, kept.join(format!("{DATABASE_FILE}{suffix}")))?;
        }
    }
    sync_folder(kept)?;
    for suffix in BESIDE {
        remove_if_present(&state.join(format!("{DATABASE_FILE}{suffix}")))?;
    }
    remove_if_present(&state.join(UPGRADE_COPY))?;
    remove_if_present(&state.join(format!("{UPGRADE_COPY}.partial")))?;
    fs::rename(prepared, &live)?;
    sync_folder(state)?;
    Ok(())
}

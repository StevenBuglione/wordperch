use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde::Serialize;
use wordperch_crypto::tink::{self, FirstKey};
use wordperch_store::{Store, StoreError, StoreOptions};

use super::ApiConfig;

const PATIENCE: Duration = Duration::from_mins(2);
const PAUSE: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum KeyState {
    Ready,
    Unavailable,
    Lost,
}

pub(super) fn state(key: Option<&Path>, db: &Connection) -> Result<KeyState, StoreError> {
    let Some(path) = key else {
        return Ok(KeyState::Unavailable);
    };
    if tink::read_key(path).is_ok() {
        return Ok(KeyState::Ready);
    }
    if missing(path) && wordperch_store::holds_sealed_data(db)? {
        return Ok(KeyState::Lost);
    }
    Ok(KeyState::Unavailable)
}

#[derive(Debug, PartialEq, Eq)]
enum Prepared {
    Kept,
    Made,
    Lost,
    Refused(String),
}

pub(super) fn before_serving(config: &ApiConfig) {
    let Some(path) = config.key_file.as_deref() else {
        return;
    };
    let shown = path.display();
    match prepare(&config.state, path) {
        Prepared::Kept => {}
        Prepared::Made => tracing::info!(
            path = %shown,
            "made this server's encryption key; keep a copy of it apart from your database backups"
        ),
        Prepared::Lost => tracing::error!(
            path = %shown,
            "the encryption key is missing, and this server already holds sign-ins locked with it. \
             WordPerch won't make a new one. Put the original key file back, then restart WordPerch"
        ),
        Prepared::Refused(reason) => tracing::error!(
            path = %shown,
            reason = %reason,
            "WordPerch couldn't save its encryption key. Let WordPerch write there, then \
             restart it. Libraries and AI accounts can't be connected until then"
        ),
    }
}

fn missing(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

fn prepare(state: &Path, path: &Path) -> Prepared {
    if fs::symlink_metadata(path).is_ok() {
        return Prepared::Kept;
    }
    let file = state.join(wordperch_store::DATABASE_FILE);
    if !file.exists() || wordperch_store::upgrade_interrupted(state) {
        return Prepared::Refused("the database isn't ready".to_owned());
    }
    in_turn(&file, path, StoreOptions::default(), PATIENCE)
}

#[expect(
    clippy::disallowed_methods,
    reason = "this runs before the server serves anyone, and another process holds the database"
)]
fn in_turn(file: &Path, path: &Path, options: StoreOptions, patience: Duration) -> Prepared {
    let begun = Instant::now();
    loop {
        match make(file, path, options) {
            Ok(prepared) => return prepared,
            Err(error) if error.is_busy() && !missing(path) => return Prepared::Kept,
            Err(error) if error.is_busy() && begun.elapsed() < patience => std::thread::sleep(PAUSE),
            Err(error) => return Prepared::Refused(error.to_string()),
        }
    }
}

fn make(file: &Path, path: &Path, options: StoreOptions) -> Result<Prepared, StoreError> {
    Store::open_with(file, options)?.write(|tx| {
        if missing(path) && wordperch_store::holds_sealed_data(tx)? {
            return Ok(Prepared::Lost);
        }
        Ok(match tink::make_first_key(path) {
            Ok(FirstKey::Made) => Prepared::Made,
            Ok(FirstKey::AlreadyThere) => Prepared::Kept,
            Err(error) => Prepared::Refused(reason(path, &error)),
        })
    })
}

fn reason(path: &Path, error: &wordperch_crypto::Error) -> String {
    if matches!(error, wordperch_crypto::Error::KeyFile) {
        return "that disk can't keep a file private to WordPerch".to_owned();
    }
    let wordperch_crypto::Error::Io(error) = error else {
        return error.to_string();
    };
    if error.kind() == ErrorKind::NotFound {
        let folder = path.parent().unwrap_or(path);
        return format!("the folder {} doesn't exist", folder.display());
    }
    let said = error.to_string();
    said.split(" (os error").next().unwrap_or_default().to_lowercase()
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

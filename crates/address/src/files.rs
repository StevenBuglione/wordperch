use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use wordperch_address_api::{KEPT_FILE, Kept, WANTED_FILE};
use wordperch_crypto::{aad, tink};
use zeroize::Zeroizing;

use crate::State;

const STATE_FILE: &str = "program.sealed";
const LARGEST: u64 = 4 << 20;

#[derive(Debug, Clone)]
pub(crate) struct Files {
    folder: PathBuf,
    key_file: PathBuf,
}

fn absent_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let staged = path.with_extension("new");
    absent_is_fine(fs::remove_file(&staged))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&staged, path)?;
    path.parent()
        .map_or(Ok(()), |folder| fs::File::open(folder)?.sync_all())
}

impl Files {
    pub(crate) fn at(folder: PathBuf, key_file: PathBuf) -> Self {
        Self { folder, key_file }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    pub(crate) fn make_folder(&self) -> io::Result<()> {
        match fs::symlink_metadata(&self.folder) {
            Ok(found) if found.is_dir() => fs::set_permissions(&self.folder, fs::Permissions::from_mode(0o700)),
            Ok(_) => Err(io::Error::from(io::ErrorKind::NotADirectory)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::DirBuilder::new().recursive(true).mode(0o700).create(&self.folder)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn kept(&self) -> Kept {
        fs::read_to_string(self.path(KEPT_FILE))
            .ok()
            .and_then(|text| Kept::read(&text))
            .unwrap_or_default()
    }

    pub(crate) fn keep(&self, kept: &Kept) -> io::Result<()> {
        self.make_folder()?;
        write_whole(&self.path(KEPT_FILE), &serde_json::to_vec(kept)?)?;
        self.want(kept.reach.is_some())
    }

    pub(crate) fn want(&self, wanted: bool) -> io::Result<()> {
        let path = self.path(WANTED_FILE);
        if wanted {
            write_whole(&path, b"")
        } else {
            absent_is_fine(fs::remove_file(path))
        }
    }

    pub(crate) fn state(&self) -> State {
        let path = self.path(STATE_FILE);
        if !fs::metadata(&path).is_ok_and(|found| found.len() <= LARGEST) {
            return State::new();
        }
        let opened = fs::read(&path).ok().and_then(|sealed| {
            let key = tink::read_key(&self.key_file).ok()?;
            let plain = Zeroizing::new(key.decrypt(&sealed, aad::ADDRESS_PROGRAM_STATE).ok()?);
            serde_json::from_slice(&plain).ok()
        });
        opened.unwrap_or_else(|| {
            tracing::warn!("the kept Tailscale sign-in can't be read with this server's key, so it needs a new one");
            State::new()
        })
    }

    pub(crate) fn keep_state(&self, state: &State) -> io::Result<()> {
        let plain = Zeroizing::new(serde_json::to_vec(state)?);
        let sealed = tink::read_key(&self.key_file)
            .and_then(|key| key.encrypt(&plain, aad::ADDRESS_PROGRAM_STATE))
            .map_err(io::Error::other)?;
        write_whole(&self.path(STATE_FILE), &sealed)
    }

    pub(crate) fn forget_state(&self) -> io::Result<()> {
        absent_is_fine(fs::remove_file(self.path(STATE_FILE)))
    }
}

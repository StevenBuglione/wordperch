use std::fs;
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use serde::Serialize;
use wordperch_updates_api::{AUTOMATIC_FILE, Automatic, LARGEST_REQUEST, REQUEST_FILE, Request, STATE_FILE, State};

const LARGEST_STATE: u64 = 1 << 20;

#[derive(Debug, Clone)]
pub(crate) struct Files(PathBuf);

fn read(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    let mut text = Vec::new();
    fs::File::open(path)?.take(most).read_to_end(&mut text)?;
    Ok(text)
}

fn write_whole(path: &Path, what: &impl Serialize) -> io::Result<()> {
    let staged = path.with_extension("new");
    match fs::remove_file(&staged) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged)?;
    file.write_all(&serde_json::to_vec(what)?)?;
    file.sync_all()?;
    fs::rename(&staged, path)?;
    path.parent()
        .map_or(Ok(()), |folder| fs::File::open(folder)?.sync_all())
}

impl Files {
    pub(crate) fn at(folder: PathBuf) -> Self {
        Self(folder)
    }

    pub(crate) fn state(&self) -> State {
        read(&self.0.join(STATE_FILE), LARGEST_STATE)
            .ok()
            .and_then(|text| State::read(&text))
            .unwrap_or_default()
    }

    pub(crate) fn automatic(&self) -> bool {
        match read(&self.0.join(AUTOMATIC_FILE), LARGEST_REQUEST) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => true,
            Err(_) => false,
            Ok(text) => serde_json::from_slice::<Automatic>(&text).is_ok_and(|kept| kept.on),
        }
    }

    pub(crate) fn choose(&self, on: bool) -> io::Result<()> {
        write_whole(&self.0.join(AUTOMATIC_FILE), &Automatic { on })
    }

    pub(crate) fn waiting(&self) -> Option<Request> {
        Request::read(&read(&self.0.join(REQUEST_FILE), LARGEST_REQUEST).ok()?)
    }

    pub(crate) fn ask(&self, request: &Request) -> io::Result<()> {
        write_whole(&self.0.join(REQUEST_FILE), request)
    }

    pub(crate) fn take_back(&self) {
        if let Err(error) = fs::remove_file(self.0.join(REQUEST_FILE))
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "a request nobody answered could not be taken back");
        }
    }
}

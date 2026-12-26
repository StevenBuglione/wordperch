use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

pub const SERVER_LOCK: &str = "server.lock";

#[derive(Debug)]
pub struct Alone {
    _held: File,
}

impl Alone {
    pub fn on(state: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(state)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(state.join(SERVER_LOCK))?;
        match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(Self { _held: file })),
            Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_server_at_a_time_uses_a_data_folder() {
        let folder = tempfile::tempdir().unwrap();
        let state = folder.path().join("state");
        let first = Alone::on(&state).unwrap();
        assert!(first.is_some());
        assert!(Alone::on(&state).unwrap().is_none());
        drop(first);
        assert!(Alone::on(&state).unwrap().is_some());
    }
}

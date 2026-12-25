use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use rustix::fs::{FlockOperation, flock};

#[derive(Debug)]
pub struct Lock(File);

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
}

fn take(path: &Path, how: FlockOperation) -> io::Result<Option<Lock>> {
    let file = open(path)?;
    match flock(&file, how) {
        Ok(()) => Ok(Some(Lock(file))),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

impl Lock {
    pub fn alone(path: &Path) -> io::Result<Option<Self>> {
        take(path, FlockOperation::NonBlockingLockExclusive)
    }

    pub fn shared_with_successor(path: &Path) -> io::Result<Option<Self>> {
        let lock = take(path, FlockOperation::NonBlockingLockShared)?;
        if let Some(Self(file)) = &lock {
            rustix::io::fcntl_setfd(file, rustix::io::FdFlags::empty())?;
        }
        Ok(lock)
    }
}

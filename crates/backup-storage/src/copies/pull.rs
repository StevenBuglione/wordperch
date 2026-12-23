use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use bytes::Bytes;
use sha2::{Digest as _, Sha256};
use wordperch_backup_storage_api::Problem;
use wordperch_crypto::copies::{HEADER, Opener, PIECE, SetKey, opened_size};
use wordperch_crypto::tokens::to_hex;

use super::patient::Patient;
use super::{Tally, apart};

const SEALED_PIECE: usize = PIECE + 16;
const PIECES: usize = 127;
const MOST_IN_MEMORY: u64 = 64 * 1024 * 1024;

enum Sink {
    Nowhere,
    Memory(Vec<u8>),
    File(File),
}

struct Opening {
    opener: Opener,
    digest: Sha256,
    sink: Sink,
}

impl Opening {
    fn take(&mut self, sealed: &[u8], ends: bool) -> Result<(), Problem> {
        let mut pieces = sealed.chunks(SEALED_PIECE).peekable();
        while let Some(piece) = pieces.next() {
            let last = ends && pieces.peek().is_none();
            let plain = self.opener.piece(piece, last).map_err(|_| Problem::Changed)?;
            self.digest.update(&plain);
            match &mut self.sink {
                Sink::Nowhere => {}
                Sink::Memory(held) => held.extend_from_slice(&plain),
                Sink::File(file) => file.write_all(&plain).map_err(|_| Problem::NotWritten)?,
            }
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Pulled {
    pub(super) identity: String,
    pub(super) sha256: String,
    pub(super) bytes: Vec<u8>,
}

async fn pull(
    storage: &Patient<'_>,
    key: &SetKey,
    name: &str,
    size: u64,
    sink: Sink,
    tally: &Tally<'_>,
) -> Result<Pulled, Problem> {
    opened_size(size).ok_or(Problem::Changed)?;
    let chunk = u64::try_from(PIECES * SEALED_PIECE).map_err(|_| Problem::Failed)?;
    let header = u64::try_from(HEADER).map_err(|_| Problem::Failed)?;
    let take = size.min(chunk + header);
    let first = storage.read(name, 0, take).await?;
    let (start, rest) = first.split_at_checked(HEADER).ok_or(Problem::Changed)?;
    let opener = key.opener(name, start).map_err(|_| Problem::Changed)?;
    let mut opening = Opening {
        opener,
        digest: Sha256::new(),
        sink,
    };
    let (mut at, mut next) = (take, first.slice_ref(rest));
    loop {
        opening = opened(opening, next, at == size).await?;
        tally.add(at.min(chunk));
        if at == size {
            break;
        }
        let take = (size - at).min(chunk);
        next = storage.read(name, at, take).await?;
        at += take;
    }
    apart(move || ended(opening)).await
}

async fn opened(mut opening: Opening, sealed: Bytes, ends: bool) -> Result<Opening, Problem> {
    apart(move || {
        opening.take(&sealed, ends)?;
        Ok(opening)
    })
    .await
}

fn ended(opening: Opening) -> Result<Pulled, Problem> {
    if !opening.opener.ended() {
        return Err(Problem::Changed);
    }
    let bytes = match opening.sink {
        Sink::Nowhere => Vec::new(),
        Sink::Memory(held) => held,
        Sink::File(file) => {
            file.sync_all().map_err(|_| Problem::NotWritten)?;
            Vec::new()
        }
    };
    Ok(Pulled {
        identity: opening.opener.identity(),
        sha256: to_hex(&opening.digest.finalize()),
        bytes,
    })
}

pub(super) async fn looked_over(
    storage: &Patient<'_>,
    key: &SetKey,
    name: &str,
    size: u64,
    tally: &Tally<'_>,
) -> Result<Pulled, Problem> {
    pull(storage, key, name, size, Sink::Nowhere, tally).await
}

pub(super) async fn in_memory(storage: &Patient<'_>, key: &SetKey, name: &str, size: u64) -> Result<Pulled, Problem> {
    if size > MOST_IN_MEMORY {
        return Err(Problem::Changed);
    }
    pull(storage, key, name, size, Sink::Memory(Vec::new()), &Tally::silent()).await
}

pub(super) async fn to_file(
    storage: &Patient<'_>,
    key: &SetKey,
    name: &str,
    size: u64,
    path: &Path,
    tally: &Tally<'_>,
) -> Result<Pulled, Problem> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|_| Problem::NotWritten)?;
    pull(storage, key, name, size, Sink::File(file), tally).await
}

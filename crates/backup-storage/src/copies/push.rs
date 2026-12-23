use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use bytes::Bytes;
use sha2::{Digest as _, Sha256};
use wordperch_backup_storage_api::{MOST_PARTS, PART, Problem, Upload};
use wordperch_crypto::copies::{PIECE, Sealer, SetKey, sealed_size};
use wordperch_crypto::tokens::to_hex;

use super::patient::Patient;
use super::{Tally, apart, sealing};

const ROOM: usize = PART + PIECE + 64;

pub(super) struct Plain<'a> {
    pub(super) path: &'a Path,
    pub(super) size: u64,
    pub(super) sha256: &'a str,
}

struct Source {
    file: File,
    sealer: Sealer,
    digest: Sha256,
    left: u64,
    ready: Vec<u8>,
    piece: Vec<u8>,
    ended: bool,
}

impl Source {
    fn open(path: &Path, size: u64, sealer: Sealer) -> Result<Self, Problem> {
        let file = File::open(path).map_err(|_| Problem::Unreadable)?;
        if file.metadata().map_or(true, |found| found.len() != size) {
            return Err(Problem::Unreadable);
        }
        Ok(Self {
            file,
            ready: sealer.header().to_vec(),
            sealer,
            digest: Sha256::new(),
            left: size,
            piece: vec![0; PIECE],
            ended: false,
        })
    }

    fn part(&mut self) -> Result<Bytes, Problem> {
        let mut out = Vec::with_capacity(ROOM);
        out.append(&mut self.ready);
        while out.len() < PART && !self.ended {
            let take = usize::try_from(self.left).unwrap_or(usize::MAX).min(PIECE);
            let piece = self.piece.get_mut(..take).ok_or(Problem::Unreadable)?;
            self.file.read_exact(piece).map_err(|_| Problem::Unreadable)?;
            self.digest.update(&*piece);
            self.left = self.left.saturating_sub(u64::try_from(take).unwrap_or(u64::MAX));
            self.ended = self.left == 0;
            let sealed = self.sealer.piece(piece, self.ended).map_err(|error| sealing(&error))?;
            out.extend_from_slice(&sealed);
        }
        if out.len() > PART {
            self.ready = out.split_off(PART);
        }
        Ok(Bytes::from(out))
    }

    const fn done(&self) -> bool {
        self.ended && self.ready.is_empty()
    }
}

async fn part(mut source: Source) -> Result<(Source, Bytes), Problem> {
    apart(move || {
        let part = source.part()?;
        Ok((source, part))
    })
    .await
}

pub(super) async fn push(
    storage: &Patient<'_>,
    key: &SetKey,
    name: &str,
    plain: &Plain<'_>,
    tally: &Tally<'_>,
) -> Result<String, Problem> {
    let size = sealed_size(plain.size);
    let most = u64::from(MOST_PARTS).saturating_mul(u64::try_from(PART).unwrap_or(u64::MAX));
    if size > most {
        return Err(Problem::Failed);
    }
    let sealer = key.sealer(name).map_err(|error| sealing(&error))?;
    let identity = sealer.identity();
    let (path, length) = (plain.path.to_owned(), plain.size);
    let source = apart(move || Source::open(&path, length, sealer)).await?;
    let (source, first) = part(source).await?;
    let source = if source.done() {
        checked(&source, plain)?;
        storage.store(name, first).await?;
        tally.add(size);
        return Ok(identity);
    } else {
        source
    };
    let upload = storage.begin(name).await?;
    let sent = async {
        let receipts = parts(storage, &upload, source, first, plain, tally).await?;
        storage.finish(&upload, &receipts, size).await
    };
    if let Err(problem) = sent.await {
        let _ = storage.give_up(&upload).await;
        return Err(problem);
    }
    Ok(identity)
}

fn checked(source: &Source, plain: &Plain<'_>) -> Result<(), Problem> {
    if to_hex(&source.digest.clone().finalize()) == plain.sha256 {
        Ok(())
    } else {
        Err(Problem::Unreadable)
    }
}

async fn parts(
    storage: &Patient<'_>,
    upload: &Upload,
    mut source: Source,
    first: Bytes,
    plain: &Plain<'_>,
    tally: &Tally<'_>,
) -> Result<Vec<String>, Problem> {
    let (mut receipts, mut next) = (Vec::new(), first);
    for number in 1..=MOST_PARTS {
        let length = u64::try_from(next.len()).unwrap_or(u64::MAX);
        receipts.push(storage.add(upload, number, next).await?);
        tally.add(length);
        if source.done() {
            checked(&source, plain)?;
            return Ok(receipts);
        }
        (source, next) = part(source).await?;
    }
    Err(Problem::Failed)
}

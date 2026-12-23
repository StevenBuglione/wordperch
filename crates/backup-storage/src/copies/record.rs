use std::collections::BTreeSet;
use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use wordperch_backup_storage_api::{Problem, Set};
use wordperch_crypto::copies::{PIECE, Sealer, sealed_size};
use wordperch_crypto::tink::Keyset;
use wordperch_store::snapshot::Manifest;
use zeroize::Zeroizing;

use super::layout::{self, Held};
use super::patient::Patient;
use super::pull::{Pulled, in_memory};
use super::sealing;

const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct Database {
    pub(super) identity: String,
    pub(super) size: u64,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    format: u32,
    pub(super) number: i64,
    pub(super) made_at: i64,
    pub(super) sent_at: i64,
    pub(super) backup: Manifest,
    pub(super) database: Database,
    keyset: String,
}

impl fmt::Debug for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Record")
            .field("number", &self.number)
            .field("made_at", &self.made_at)
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct Versioned {
    format: u32,
}

pub(super) struct Making<'a> {
    pub(super) number: i64,
    pub(super) made_at: i64,
    pub(super) sent_at: i64,
    pub(super) backup: Manifest,
    pub(super) database: Database,
    pub(super) keyset: &'a Keyset,
}

impl Record {
    pub(super) fn new(making: Making<'_>) -> Self {
        Self {
            format: FORMAT,
            number: making.number,
            made_at: making.made_at,
            sent_at: making.sent_at,
            backup: making.backup,
            database: making.database,
            keyset: STANDARD.encode(&*making.keyset.to_bytes()),
        }
    }

    fn parse(bytes: &[u8]) -> Result<Self, Problem> {
        let version: Versioned = serde_json::from_slice(bytes).map_err(|_| Problem::Changed)?;
        if version.format > FORMAT {
            return Err(Problem::NewerCopy);
        }
        serde_json::from_slice(bytes).map_err(|_| Problem::Changed)
    }

    pub(super) fn keyset(&self) -> Result<Keyset, Problem> {
        let bytes = Zeroizing::new(STANDARD.decode(&self.keyset).map_err(|_| Problem::Changed)?);
        Keyset::parse(&bytes).map_err(|_| Problem::Changed)
    }

    pub(super) fn books(&self, set: &Set) -> Result<BTreeSet<String>, Problem> {
        self.backup
            .originals
            .iter()
            .map(|original| book_name(set, &original.sha256))
            .collect()
    }

    pub(super) fn bytes(&self) -> u64 {
        self.backup.originals.iter().fold(self.backup.bytes, |total, original| {
            total.saturating_add(original.bytes)
        })
    }

    pub(super) fn complete(&self, set: &Set, copy: &str, held: &Held) -> bool {
        self.database.size == sealed_size(self.backup.bytes)
            && held.size(&layout::database(&set.id, copy)) == Some(self.database.size)
            && self.backup.originals.iter().all(|original| {
                book_name(set, &original.sha256).is_ok_and(|name| held.size(&name) == Some(sealed_size(original.bytes)))
            })
    }

    pub(super) fn sealed(&self, set: &Set, copy: &str) -> Result<Bytes, Problem> {
        let plain = Zeroizing::new(serde_json::to_vec(self).map_err(|_| Problem::Failed)?);
        let name = layout::record(&set.id, copy);
        let mut sealer: Sealer = set.key.sealer(&name).map_err(|error| sealing(&error))?;
        let mut out = sealer.header().to_vec();
        let mut pieces = plain.chunks(PIECE).peekable();
        while let Some(piece) = pieces.next() {
            let closed = sealer.piece(piece, pieces.peek().is_none());
            out.extend_from_slice(&closed.map_err(|error| sealing(&error))?);
        }
        Ok(Bytes::from(out))
    }
}

pub(super) fn book_name(set: &Set, sha256: &str) -> Result<String, Problem> {
    let name = set.key.name_of(sha256).map_err(|error| sealing(&error))?;
    Ok(layout::book(&set.id, &name))
}

pub(super) async fn read(storage: &Patient<'_>, set: &Set, copy: &str, held: &Held) -> Result<Record, Problem> {
    let name = layout::record(&set.id, copy);
    let size = held.size(&name).ok_or(Problem::Changed)?;
    let Pulled { bytes, .. } = in_memory(storage, &set.key, &name, size).await?;
    Record::parse(&Zeroizing::new(bytes))
}

use serde::{Deserialize, Serialize};

use super::upkeep::ServerBackups;
use crate::wire::Wire;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupStorageChange {
    #[wire(description = "The S3 service's address, such as https://s3.example.com. https:// may be left out.")]
    pub address: String,
    pub bucket: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The service's region. Left out, the server takes it from the address, or uses us-east-1."
    )]
    pub region: Option<String>,
    #[wire(description = "The access key's ID")]
    pub key_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The access key's secret. Left out keeps the saved one; a new address, bucket or key ID needs it again. It is never sent back."
    )]
    pub secret: Option<String>,
}

impl std::fmt::Debug for BackupStorageChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupStorageChange").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SentCopy {
    #[wire(description = "Copies are numbered in the order they were made; a higher number is newer")]
    pub number: i64,
    #[wire(description = "When the backup in it was made, in Unix seconds")]
    pub made_at: i64,
    #[wire(description = "When it had been sent, read back and checked, in Unix seconds")]
    pub sent_at: i64,
    #[wire(minimum = 0, description = "The size of the backup in it")]
    pub bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyProgress {
    #[wire(minimum = 0, description = "Bytes sent and read back so far")]
    pub done: i64,
    #[wire(minimum = 0, description = "0 until it is known")]
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyProblem {
    #[wire(
        description = "storage_key_refused, storage_full, storage_busy, storage_unreachable, storage_changed, storage_failed, copy_key_locked or copy_unreadable; more may follow"
    )]
    pub reason: String,
    #[wire(description = "What to do about it")]
    pub advice: String,
    #[wire(description = "When copying first failed, in Unix seconds")]
    pub since: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupStorage {
    pub address: String,
    pub bucket: String,
    pub region: String,
    pub key_id: String,
    #[wire(description = "Whether backups are copied. Copying starts once the owner has confirmed the recovery key.")]
    pub on: bool,
    #[wire(
        description = "A new recovery key was shown and the owner hasn't confirmed it yet. An earlier key stays in use until then."
    )]
    pub unconfirmed: bool,
    #[wire(description = "The last copy that was sent, read back and checked")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last: Option<SentCopy>,
    #[wire(description = "The copy that is being sent now")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sending: Option<CopyProgress>,
    #[wire(description = "Why the last try failed. The server tries again every hour.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub problem: Option<CopyProblem>,
    #[wire(
        description = "When the server last noticed that a copy it had checked was gone from the storage, in Unix seconds"
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub gone_at: Option<i64>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupStorageSaved {
    #[wire(
        description = "The new recovery key, shown this once. The server keeps no way to show it again, and nobody can open the copies without it. null when the recovery key stays the same."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub recovery_key: Option<String>,
    pub backups: ServerBackups,
}

impl std::fmt::Debug for BackupStorageSaved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupStorageSaved").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecoveryKeyConfirmation {
    #[wire(description = "The last four characters of the recovery key")]
    pub end: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupCopySearch {
    #[wire(description = "Where the copies are. Left out, the server looks in the storage it copies to.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub storage: Option<BackupStorageChange>,
    #[wire(description = "Spaces, dashes and small letters don't matter. It is used for this request and not kept.")]
    pub recovery_key: String,
}

impl std::fmt::Debug for BackupCopySearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupCopySearch").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupCopy {
    #[wire(description = "Names this copy when restoring it")]
    pub copy: String,
    #[wire(
        description = "Copies are numbered in the order they were made. The number and time come from inside the encrypted copy, so an old copy can't pass for a new one."
    )]
    pub number: i64,
    #[wire(description = "When the backup in it was made, in Unix seconds")]
    pub made_at: i64,
    #[wire(minimum = 0, description = "The size of the backup in it")]
    pub bytes: i64,
    #[wire(minimum = 0, description = "How many private books it holds")]
    pub books: i64,
    #[wire(description = "Whether every file is there. A copy that lost one can't be restored.")]
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupCopies {
    #[wire(description = "Newest first")]
    pub copies: Vec<BackupCopy>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupCopyRestore {
    #[wire(description = "Where the copies are. Left out, the server looks in the storage it copies to.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub storage: Option<BackupStorageChange>,
    pub recovery_key: String,
    #[wire(description = "A copy from the list")]
    pub copy: String,
}

impl std::fmt::Debug for BackupCopyRestore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupCopyRestore").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyFetch {
    #[wire(minimum = 0, description = "Bytes fetched and checked so far")]
    pub done: i64,
    #[wire(minimum = 0, description = "0 until it is known")]
    pub total: i64,
    #[wire(description = "Why it stopped, as a code. Nothing on the server changed.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[wire(description = "What to do about it")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub advice: Option<String>,
}

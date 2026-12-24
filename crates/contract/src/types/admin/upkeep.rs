use serde::{Deserialize, Serialize};

use super::copies::{BackupStorage, CopyFetch};
use super::server::ServerJob;
use crate::types::PluginNeed;
use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum BackupOrigin {
    #[serde(rename = "manual")]
    Manual,
    #[serde(rename = "nightly")]
    Nightly,
    #[serde(rename = "before-restore")]
    BeforeRestore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedBackup {
    #[wire(description = "The backup's folder in the server's backup directory")]
    pub name: String,
    #[wire(
        description = "manual: a person made it, and only a person deletes it. nightly: the server keeps the newest seven and one for each of the four weeks before. before-restore: what a restore replaced; the newest three stay."
    )]
    pub origin: BackupOrigin,
    #[wire(description = "When it was made, in Unix seconds")]
    pub at: i64,
    #[wire(
        description = "The size of its database and originals. Backups share originals that haven't changed, so several take less than their sum."
    )]
    #[wire(minimum = 0)]
    pub bytes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum RestoreStatusState {
    #[serde(rename = "preparing")]
    Preparing,
    #[serde(rename = "restarting")]
    Restarting,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RestoreStatus {
    #[wire(description = "The name of the backup being restored")]
    pub backup: String,
    #[wire(
        description = "preparing: the server still answers with today's data. restarting: it stops answering for a moment. done: it runs with the backup's data. failed: it kept, or went back to, the data it had."
    )]
    pub state: RestoreStatusState,
    #[wire(description = "When it reached this state, in Unix seconds")]
    pub at: i64,
    #[wire(description = "Why it failed, as a code")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[wire(description = "What to do about the failure")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub advice: Option<String>,
    #[wire(
        description = "Once done: whether access taken away since the backup stayed away: revoked keys and app passwords, removed passkeys, agent tokens that may no longer make changes and narrower permissions. false when the server couldn't read all of it, so some may be back."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub access_kept: Option<bool>,
    #[wire(
        description = "Once done: the people whose password went back to the one in the backup. null when the server couldn't tell, and for an API key."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passwords: Option<Vec<String>>,
    #[wire(
        description = "Once done: the people with a passkey in the backup that was removed since and stays removed. They sign in with the password or recovery code from the backup. null when the server couldn't tell, and for an API key."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passkeys: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupEffects {
    #[wire(
        description = "The people whose password in this backup isn't the one they have now, by name. null when the server couldn't tell."
    )]
    #[wire(nullable)]
    pub passwords: Option<Vec<String>>,
    #[wire(
        description = "The people with a passkey in this backup that has been removed since. It stays removed. null when the server couldn't tell."
    )]
    #[wire(nullable)]
    pub passkeys: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerBackups {
    #[wire(description = "Newest first. Reading the list doesn't check the files; restoring does.")]
    pub backups: Vec<SavedBackup>,
    #[wire(description = "The backup that is waiting or running now")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub running: Option<ServerJob>,
    #[wire(description = "The last backup, when it failed")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub failed: Option<ServerJob>,
    #[wire(description = "Whether the server backs itself up every night")]
    pub nightly: bool,
    #[wire(description = "The restore that is under way, or the last one")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub restore: Option<RestoreStatus>,
    #[wire(description = "Where encrypted copies of the backups go, once the owner has set it up")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub storage: Option<BackupStorage>,
    #[wire(
        description = "The copy being fetched from the storage to restore it, or why the last one couldn't be. The restore itself follows in restore."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub fetching: Option<CopyFetch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The plugin that keeps the copies, while it isn't running. Nothing is copied until it is."
    )]
    pub storage_plugin: Option<PluginNeed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True after a restore until the storage is set up again, because no backup holds its address and keys"
    )]
    pub storage_lost: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAlert {
    #[wire(description = "Names this alert when snoozing it")]
    pub id: String,
    #[wire(
        description = "backup_failed, backup_missing, copy_failed, copy_gone, disk_full, library_silent, approval_waiting or server_update; more kinds may follow"
    )]
    pub kind: String,
    #[wire(description = "When the problem began, in Unix seconds")]
    pub since: i64,
    #[wire(description = "A library's or plugin's name, the newer version, or how full the disk is, such as 93%")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    #[wire(
        description = "What fixes it: back_up, open_backups, open_libraries, open_plugins or open_update; more may follow"
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAlerts {
    #[wire(description = "What needs the owner now, oldest first, without those put off")]
    pub alerts: Vec<ServerAlert>,
    #[wire(description = "Problems that still stand but were put off, oldest first")]
    pub set_aside: Vec<ServerAlert>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerGlance {
    #[wire(description = "What needs the owner now, oldest first, without those put off")]
    pub alerts: Vec<ServerAlert>,
    #[wire(description = "Problems that still stand but were put off, oldest first")]
    pub set_aside: Vec<ServerAlert>,
    #[wire(description = "Messages from readers that nobody has opened")]
    pub messages: i64,
    #[wire(description = "People with an account on this server")]
    pub people: i64,
    #[wire(description = "People with an invitation they haven't used and that still works")]
    pub invited: i64,
    #[wire(
        description = "Devices of the asking admin that may open administration. Null when asked with a server code"
    )]
    pub devices: Option<i64>,
    #[wire(
        description = "How many books the server's libraries hold, without those turned off. Null before a first sync ends"
    )]
    pub books: Option<i64>,
    #[wire(description = "Folders chosen for music. Null without a music plugin, or when one can't say")]
    pub music_folders: Option<i64>,
    pub plugins: i64,
    pub backups: ServerGlanceBackups,
    pub clock: ServerGlanceClock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerGlanceBackups {
    #[wire(description = "One is waiting or being made")]
    pub running: bool,
    #[wire(
        description = "When the newest backup on the server was made, in Unix seconds, without those made before a restore. Null without one"
    )]
    pub last: Option<i64>,
    #[wire(
        description = "When the next nightly backup is due, in Unix seconds, if the server is on by then. Null with nightly backups off"
    )]
    pub next: Option<i64>,
    #[wire(
        description = "Nights that ended without a backup since the last one that worked, even if that one was deleted. Null when the server can't know, or with nightly backups off"
    )]
    pub missed_nights: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerGlanceClock {
    #[wire(description = "The server's time, in Unix seconds")]
    pub now: i64,
    #[wire(description = "The server's time zone, such as Europe/Madrid. Null if it has no name")]
    pub zone: Option<String>,
    #[wire(description = "Seconds the server's time zone is ahead of UTC now")]
    pub offset: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ServerInstall {
    #[serde(rename = "container")]
    Container,
    #[serde(rename = "nix")]
    Nix,
    #[serde(rename = "other")]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerUpdate {
    #[wire(description = "The version this server runs")]
    pub current: String,
    #[wire(description = "The newest published version, once one is known")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub latest: Option<String>,
    #[wire(description = "Whether the newest version is newer than this server's")]
    pub newer: bool,
    #[wire(description = "Where to read what changed")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub notes: Option<String>,
    #[wire(description = "Whether the server looks for new versions once a day")]
    pub checks: bool,
    #[wire(description = "When it last got an answer, in Unix seconds")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub checked_at: Option<i64>,
    #[wire(description = "How the server was installed, which decides how it is updated")]
    pub install: ServerInstall,
}

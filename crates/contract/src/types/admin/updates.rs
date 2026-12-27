use crate::wire::Wire;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ServerInstall {
    #[serde(rename = "container")]
    Container,
    #[serde(rename = "nix")]
    Nix,
    #[serde(rename = "managed")]
    Managed,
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
    #[wire(description = "What the newest version brings, one plain sentence each")]
    pub whats_new: Vec<String>,
    #[wire(
        description = "Whether new versions go on by themselves at night. Absent on a server that can't replace itself."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub automatic: Option<bool>,
    #[wire(
        description = "True when the newest version failed here or someone went back from it, so it never goes on by itself"
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub set_aside: Option<bool>,
    #[wire(description = "The version the server can go back to, while it still has it")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub back: Option<ServerBack>,
    #[wire(description = "The change that is running, or the last one that ended")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub change: Option<ServerChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerBack {
    #[wire(description = "The version before this one")]
    pub version: String,
    #[wire(description = "When this version replaced it, in Unix seconds")]
    pub since: i64,
    #[wire(
        description = "Whether everything written since stays in place. Otherwise the data returns to the backup from before the update, and what readers wrote since is added to it where the older version can store it. All of it is kept in a file on the server."
    )]
    pub keeps_writing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ServerChangeKind {
    #[serde(rename = "update")]
    Update,
    #[serde(rename = "back")]
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ServerChangeState {
    #[serde(rename = "asked")]
    Asked,
    #[serde(rename = "preparing")]
    Preparing,
    #[serde(rename = "trying")]
    Trying,
    #[serde(rename = "backingUp")]
    BackingUp,
    #[serde(rename = "restarting")]
    Restarting,
    #[serde(rename = "checking")]
    Checking,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "wentBack")]
    WentBack,
    #[serde(rename = "refused")]
    Refused,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerChange {
    #[wire(description = "Whether it moves to a newer version or back to the one before")]
    pub kind: ServerChangeKind,
    #[wire(description = "The version it moves to")]
    pub version: String,
    #[wire(
        description = "How far it is. done, wentBack and refused are its three ends: it works, it didn't work and the version before runs again, or nothing was changed."
    )]
    pub state: ServerChangeState,
    #[wire(description = "The same for a progress bar, from 0 to 100")]
    pub percent: i64,
    #[wire(description = "Whether the server began it by itself at night")]
    pub automatic: bool,
    #[wire(description = "When it began, or when it ended if it has, in Unix seconds")]
    pub at: i64,
    #[wire(description = "Why it didn't work, after wentBack and refused")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub problem: Option<ServerFault>,
    #[wire(
        description = "After an update that follows going back: how many things readers wrote are here again, because the version before had no place for them"
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub returned: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerFault {
    #[wire(description = "Its name in the list of problems, such as disk_full")]
    pub code: String,
    #[wire(description = "What is wrong and what fixes it, in a sentence or two")]
    pub cause: String,
    #[wire(description = "Whether only a person can fix it")]
    pub needs_person: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerVersionChoice {
    #[wire(description = "The version the person saw and agreed to, by its number alone")]
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutomaticUpdates {
    #[wire(description = "Whether new versions go on by themselves at night")]
    pub on: bool,
}

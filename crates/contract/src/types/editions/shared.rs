use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedCommand {
    #[wire(format = "uuid")]
    pub epoch: String,
    pub revision: i64,
    #[wire(format = "uuid")]
    pub operation_id: String,
    pub action: SharedCommandAction,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1)]
    pub observed_end: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 60, maximum = 2400)]
    pub wpm: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SharedCommandAction {
    #[serde(rename = "play")]
    Play,
    #[serde(rename = "heartbeat")]
    Heartbeat,
    #[serde(rename = "pause")]
    Pause,
    #[serde(rename = "offer")]
    Offer,
    #[serde(rename = "cancel_offer")]
    CancelOffer,
    #[serde(rename = "accept")]
    Accept,
    #[serde(rename = "reclaim")]
    Reclaim,
    #[serde(rename = "finish")]
    Finish,
    #[serde(rename = "next")]
    Next,
    #[serde(rename = "speed")]
    Speed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedReply {
    pub accepted_revision: i64,
    pub snapshot: SharedSnapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedSnapshot {
    #[wire(format = "uuid")]
    pub session_id: String,
    #[wire(format = "uuid")]
    pub device_id: String,
    pub title: String,
    pub href: String,
    pub offset: i64,
    #[wire(minimum = 60, maximum = 2400)]
    pub wpm: i64,
    pub playing: bool,
    pub started_at: i64,
    pub writer: SharedSnapshotWriter,
    #[wire(format = "uuid")]
    pub epoch: String,
    pub revision: i64,
    pub pending: Option<SharedSnapshotPending>,
    pub lease_until: i64,
    pub server_time: i64,
    pub has_next: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SharedSnapshotPending {
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "tv")]
    Tv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum SharedSnapshotWriter {
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "tv")]
    Tv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedStart {
    #[wire(format = "uuid")]
    pub device_id: String,
    pub href: String,
    pub offset: i64,
    #[wire(minimum = 60, maximum = 2400)]
    pub wpm: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SharedText {
    #[wire(format = "uuid")]
    pub session_id: String,
    pub href: String,
    pub text: String,
    #[wire(pattern = "^[0-9a-f]{64}$")]
    pub sha256: String,
}

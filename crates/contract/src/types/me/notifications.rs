use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    pub items: Vec<InboxItem>,
    pub unread: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub id: String,
    pub kind: InboxItemKind,
    pub title: String,
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    pub at: i64,
    pub unread: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub waits_for: Option<i64>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The device a security notice is about, while it is still signed in. \"It isn't me\" signs it out."
    )]
    pub device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The reader's helper that wrote it, while it is still there."
    )]
    pub helper_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum InboxItemKind {
    #[serde(rename = "book")]
    Book,
    #[serde(rename = "books")]
    Books,
    #[serde(rename = "xray")]
    Xray,
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "reply")]
    Reply,
    #[serde(rename = "loan")]
    Loan,
    #[serde(rename = "helper")]
    Helper,
    #[serde(rename = "draft")]
    Draft,
    #[serde(rename = "security")]
    Security,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushConfig {
    #[wire(description = "P-256 public key, base64url, 65 octets")]
    pub web_push_key: String,
    pub relay: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushDeviceInput {
    #[wire(max_length = 60)]
    pub name: String,
    pub transport: PushDeviceInputTransport,
    #[wire(description = "An https push endpoint, or an APNs device token (hex) for relay")]
    #[wire(max_length = 1000)]
    pub endpoint: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub p256dh: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub auth: Option<String>,
    #[wire(description = "News the reader routes to phones only reaches phones")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""phone""#)]
    pub form: Option<PushDeviceInputForm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = -840, maximum = 840)]
    pub utc_offset_minutes: Option<i64>,
}

impl std::fmt::Debug for PushDeviceInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushDeviceInput").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PushDeviceInputForm {
    #[serde(rename = "phone")]
    Phone,
    #[serde(rename = "tablet")]
    Tablet,
    #[serde(rename = "computer")]
    Computer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PushDeviceInputTransport {
    #[serde(rename = "webpush")]
    Webpush,
    #[serde(rename = "unifiedpush")]
    Unifiedpush,
    #[serde(rename = "relay")]
    Relay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushTestResult {
    pub sent: bool,
}

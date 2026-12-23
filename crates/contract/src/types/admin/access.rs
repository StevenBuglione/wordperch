use serde::{Deserialize, Serialize};

use crate::types::SignedInDeviceKind;
use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AdminApprovalStatus {
    Waiting,
    Approved,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminApproval {
    pub id: String,
    pub state: AdminApprovalStatus,
    #[wire(format = "int64")]
    pub requested_at: i64,
    #[wire(format = "int64")]
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
pub struct AdminAccess {
    #[wire(description = "Whether this reading account is the admin")]
    pub linked: bool,
    #[wire(description = "Whether this device may open administration")]
    pub trusted: bool,
    #[wire(description = "Whether administration is open on this device now")]
    pub open: bool,
    #[wire(description = "Whether the open administration here can link this account and trust this device")]
    pub can_link: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether a server code entered in this sign-in moments ago can link it without a password"
    )]
    pub after_code: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Whether no reading account is the admin yet")]
    pub unclaimed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        format = "int64",
        description = "Until when this sign-in can become the admin with a new WordPerch account, as the server computer allowed"
    )]
    pub appointed_until: Option<i64>,
    #[wire(description = "Whether another trusted device can approve this one")]
    pub can_ask: bool,
    #[wire(description = "Whether the account has a WordPerch password to confirm with")]
    pub password: bool,
    #[wire(description = "Whether the account has a passkey to confirm with")]
    pub passkey: bool,
    #[wire(description = "Whether this device was given a secret to confirm with")]
    pub device_secret: bool,
    #[serde(default)]
    #[wire(optional, nullable, description = "This device's own request to be trusted")]
    pub approval: Option<AdminApproval>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Exactly one of password and afterCode")]
pub struct AdminTrustRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 1024,
        description = "The password of the reading account being linked, entered now"
    )]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Use the server code entered in this sign-in within the last five minutes, once"
    )]
    pub after_code: Option<bool>,
    #[wire(description = "Ask for a secret to keep in the device's secure storage behind Face ID or a fingerprint.")]
    pub device_secret: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminAccountRequest {
    #[wire(max_length = 64)]
    pub username: String,
    #[wire(format = "password", max_length = 1024)]
    pub password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Use the server code entered in this sign-in within the last five minutes, once, instead of an appointment"
    )]
    pub after_code: Option<bool>,
    #[wire(description = "Ask for a secret to keep in the device's secure storage behind Face ID or a fingerprint.")]
    pub device_secret: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminAccountCreated {
    #[wire(description = "Shown once. It resets the password if it is forgotten.")]
    pub recovery_code: String,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        pattern = "^[A-Za-z0-9_-]{43}$",
        description = "Shown once. The server keeps only its verifier."
    )]
    pub device_secret: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminDeviceSecret {
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        pattern = "^[A-Za-z0-9_-]{43}$",
        description = "Shown once. The server keeps only its verifier."
    )]
    pub device_secret: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Exactly one of password and deviceSecret")]
pub struct AdminOpenRequest {
    #[serde(default)]
    #[wire(optional, nullable, format = "password", max_length = 1024)]
    pub password: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, pattern = "^[A-Za-z0-9_-]{43}$")]
    pub device_secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "With a password, replace this device's secret, for example after its enrolled faces changed"
    )]
    pub new_device_secret: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminApprovalRequest {
    pub id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub device: Option<String>,
    pub kind: SignedInDeviceKind,
    pub account: String,
    #[wire(format = "int64")]
    pub requested_at: i64,
    #[wire(format = "int64")]
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminApprovalRequests {
    pub requests: Vec<AdminApprovalRequest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AdminDecisionChoice {
    Approve,
    Refuse,
    SignOut,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminDecision {
    #[wire(description = "sign_out refuses and ends the asking device's sign-in")]
    pub decision: AdminDecisionChoice,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        format = "password",
        max_length = 1024,
        description = "Approving needs exactly one of password and deviceSecret"
    )]
    pub password: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, pattern = "^[A-Za-z0-9_-]{43}$")]
    pub device_secret: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminApprovalFinish {
    pub id: String,
    pub device_secret: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TrustedAdminDevice {
    pub id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    pub kind: SignedInDeviceKind,
    #[wire(format = "int64")]
    pub trusted_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_active_at: Option<i64>,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct TrustedAdminDevices {
    #[serde(default)]
    #[wire(optional, nullable, description = "The reading account linked as the admin")]
    pub account: Option<String>,
    pub devices: Vec<TrustedAdminDevice>,
}

impl std::fmt::Debug for AdminTrustRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminTrustRequest").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AdminAccountRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminAccountRequest").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AdminAccountCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminAccountCreated").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AdminDeviceSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminDeviceSecret").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AdminOpenRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminOpenRequest").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AdminDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminDecision")
            .field("decision", &self.decision)
            .finish_non_exhaustive()
    }
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<AdminAccess>();
    registry.include::<AdminAccountCreated>();
    registry.include::<AdminAccountRequest>();
    registry.include::<AdminApproval>();
    registry.include::<AdminApprovalFinish>();
    registry.include::<AdminApprovalRequest>();
    registry.include::<AdminApprovalRequests>();
    registry.include::<AdminApprovalStatus>();
    registry.include::<AdminDecision>();
    registry.include::<AdminDecisionChoice>();
    registry.include::<TrustedAdminDevice>();
    registry.include::<TrustedAdminDevices>();
    registry.include::<AdminDeviceSecret>();
    registry.include::<AdminOpenRequest>();
    registry.include::<AdminTrustRequest>();
}

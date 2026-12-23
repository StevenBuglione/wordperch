use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum SignedInDeviceKind {
    Unknown,
    Phone,
    Tablet,
    Browser,
    Tv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SignedInDevice {
    pub id: String,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The name its reader chose, or the one the device gave. Null until a sign-in made before devices had names is next used."
    )]
    pub name: Option<String>,
    pub kind: SignedInDeviceKind,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub signed_in_at: Option<i64>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        format = "int64",
        description = "When it last used this server, to within a few minutes"
    )]
    pub last_active_at: Option<i64>,
    #[wire(description = "Whether this is the device asking")]
    pub current: bool,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The book open on a TV now. Only its own reader is told."
    )]
    pub reading: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SignedInDevices {
    #[wire(description = "This device first, then the most recently used")]
    pub devices: Vec<SignedInDevice>,
    #[wire(
        description = "Whether signing out all the others takes the account password. A device that may open administration doesn't need it."
    )]
    pub password_to_sign_out_others: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignOutOthers {
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        max_length = 1024,
        description = "The account password, when passwordToSignOutOthers says it is needed"
    )]
    pub password: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceName {
    #[wire(min_length = 1, max_length = 60)]
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    SignedIn,
    SignedOut,
    SignedOutRemotely,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    #[wire(
        description = "signed_out_remotely means this sign-in was ended from another device, so the app deletes the books it saved here"
    )]
    pub state: SessionStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "What an admin sees of someone else's device. Never an address, a location or a book.")]
pub struct HouseholdDevice {
    pub id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    pub kind: SignedInDeviceKind,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_active_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdDevices {
    pub devices: Vec<HouseholdDevice>,
}

impl std::fmt::Debug for SignOutOthers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignOutOthers").finish_non_exhaustive()
    }
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<DeviceName>();
    registry.include::<HouseholdDevice>();
    registry.include::<HouseholdDevices>();
    registry.include::<SessionState>();
    registry.include::<SessionStatus>();
    registry.include::<SignedInDevice>();
    registry.include::<SignedInDeviceKind>();
    registry.include::<SignedInDevices>();
    registry.include::<SignOutOthers>();
}

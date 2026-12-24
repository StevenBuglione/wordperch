use crate::wire::Wire;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AddressReach {
    #[serde(rename = "private")]
    Private,
    #[serde(rename = "public")]
    Public,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AddressPhase {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "signIn")]
    SignIn,
    #[serde(rename = "approve")]
    Approve,
    #[serde(rename = "approvePublic")]
    ApprovePublic,
    #[serde(rename = "certificate")]
    Certificate,
    #[serde(rename = "checking")]
    Checking,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "trouble")]
    Trouble,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddressProblem {
    #[wire(description = "Its name in the list of problems, such as tailscale_sign_in_ended")]
    pub code: String,
    #[wire(description = "What is wrong and what fixes it, in a sentence or two")]
    pub cause: String,
    #[wire(description = "Whether only a person can fix it")]
    pub needs_person: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerAddress {
    #[wire(description = "Whether this installation can make itself a secure address")]
    pub available: bool,
    #[wire(description = "The address someone set up by hand. WordPerch never replaces it.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub own_address: Option<String>,
    #[wire(
        description = "Who reaches the server: private for the owner's own devices, public for anyone who opens its address. Absent while it is off."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reach: Option<AddressReach>,
    #[wire(description = "How far making the address is")]
    pub phase: AddressPhase,
    #[wire(description = "The same for a progress bar, from 0 to 100")]
    pub percent: i64,
    #[wire(
        description = "The Tailscale page a person has to open now, in the phases signIn, approve and approvePublic"
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub link: Option<String>,
    #[wire(description = "The secure address, once there is one")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub origin: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub problem: Option<AddressProblem>,
    #[wire(description = "When Tailscale asks for a new sign-in, in Unix seconds. Absent if it never does.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub signed_in_until: Option<i64>,
    #[wire(description = "Whether that is less than 14 days away")]
    pub ends_soon: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddressChoice {
    #[wire(description = "Who may reach the server, or absent to turn the secure address off and forget the sign-in")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reach: Option<AddressReach>,
}

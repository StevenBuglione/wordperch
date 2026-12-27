use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiAccount {
    pub provider: String,
    pub state: AiAccountState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiAccountState {
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "other_account")]
    OtherAccount,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiCode {
    #[wire(max_length = 2048)]
    pub code: String,
}

impl std::fmt::Debug for AiCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiCode").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiConnection {
    pub provider: String,
    pub label: String,
    pub domain: String,
    pub state: AiConnectionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub method: Option<AiConnectionMethod>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[wire(
        description = "For an api_key provider, the vault slot (kind/provider) its key is pasted into with linkCredential."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub credential: Option<String>,
    #[wire(description = "The reading tasks the provider declared it may run for this reader.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tasks: Option<Vec<String>>,
    #[wire(description = "Who pays, as the provider declared it for consent screens.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cost: Option<String>,
    #[wire(description = "What the provider receives and keeps, as it declared it for consent screens.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub data_handling: Option<String>,
    #[wire(
        description = "With not_for_you: why this reader can't connect it yet, such as ChatGPT through Codex, which serves only the server's operator."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[wire(description = "The harness that runs it, such as opencode (#207): Settings lists it under that harness.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub harness: Option<String>,
    #[wire(
        description = "The provider's declared badge letters (#202), such as OR: the chat's account picker draws them (#211)."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub monogram: Option<String>,
    #[wire(
        description = "What this reader must read and agree to before connecting. Null when there is nothing to agree to."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub disclosure: Option<AiDisclosure>,
    #[wire(
        description = "What the program's maker asks this reader the first time they talk with it (#320). Only for the reader who may use its voice. Null when it asks nothing."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub question: Option<AiQuestion>,
    #[wire(description = "The provider's page where the reader sees and ends the access. Null when none is known.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub manage: Option<String>,
    #[wire(
        description = "This reader's latest sign-ins and sign-outs of this account, newest first, at most six. They stay after the account is disconnected. Empty on a TV."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub history: Option<Vec<AiSignInEvent>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSignInEvent {
    pub what: AiSignInEventKind,
    #[wire(format = "int64")]
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiSignInEventKind {
    #[serde(rename = "signed_in")]
    SignedIn,
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "refused")]
    Refused,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiQuestion {
    #[wire(description = "Names this text. It changes with the text, and the reader is asked again.")]
    pub version: String,
    #[wire(description = "Who asks.")]
    pub vendor: String,
    #[wire(description = "Plain sentences, one point each.")]
    pub points: Vec<String>,
    #[wire(description = "The maker's own pages the reader agrees to.")]
    pub links: Vec<AiQuestionLink>,
    #[wire(description = "What the reader may allow. It starts off.")]
    pub label: String,
    #[wire(description = "What it allows.")]
    pub about: String,
    #[wire(description = "Where the choice applies, such as everywhere the reader uses the program.")]
    pub reach: String,
    #[wire(
        description = "waiting: not answered. given: answered, and passed on when the reader first talks. passed: the program took the answer. elsewhere: the program didn't ask, because the reader's account already holds an answer."
    )]
    pub state: AiQuestionState,
    #[wire(description = "The reader's own choice, when given or passed.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub choice: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiQuestionLink {
    pub label: String,
    pub address: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiQuestionState {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "given")]
    Given,
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "elsewhere")]
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiAnswer {
    #[wire(description = "The version of the question the reader was shown.", max_length = 128)]
    pub version: String,
    #[wire(description = "Whether the reader allows what the question names.")]
    pub choice: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiDisclosure {
    #[wire(description = "Names this text. It changes with the text, and the reader is asked again.")]
    pub version: String,
    #[wire(description = "The reader must also confirm being 18 or older.")]
    pub adults_only: bool,
    #[wire(description = "Plain sentences, one point each.")]
    pub points: Vec<String>,
    #[wire(description = "Where the reader removes the program's access to their account.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub manage: Option<String>,
    #[wire(
        description = "Whether this reader has agreed to this text. Until then the state is signed_out, or needs_sign_in when they agreed to an earlier one."
    )]
    pub agreed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiAgreement {
    #[wire(
        description = "The version of the disclosure the reader was shown.",
        max_length = 128
    )]
    pub version: String,
    #[wire(description = "The reader confirmed being 18 or older.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub adult: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiConnectionMethod {
    #[serde(rename = "device_code")]
    DeviceCode,
    #[serde(rename = "paste_code")]
    PasteCode,
    #[serde(rename = "api_key")]
    ApiKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiConnectionState {
    #[serde(rename = "signed_out")]
    SignedOut,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "needs_sign_in")]
    NeedsSignIn,
    #[serde(rename = "other_account")]
    OtherAccount,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "not_for_you")]
    NotForYou,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiConnections {
    pub connections: Vec<AiConnection>,
    #[wire(description = "False on a TV, which shows Connect from your phone instead.")]
    pub sign_in_here: bool,
    #[wire(
        description = "Accounts this reader disconnected without a confirmation that the access ended (#195). Each stays until settleAiAccess. Empty on a TV."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub unresolved: Option<Vec<AiUnresolved>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiUnresolved {
    pub provider: String,
    pub label: String,
    #[wire(description = "The provider's page where the reader ends the access.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub page: Option<String>,
    #[wire(description = "Whether the sign-in may still be on this server, because its program could not sign out.")]
    pub held: bool,
    #[wire(format = "int64")]
    pub since: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiDisconnected {
    pub provider: String,
    #[wire(description = "Whether the sign-in is gone from this server.")]
    pub removed: bool,
    #[wire(
        description = "What became of the access at the provider. revoked: the provider confirmed it ended. open: only this server's copy is gone, because WordPerch can't end it there. unresolved: nobody confirmed it, and listAiConnections shows it until settleAiAccess. Null when nothing was connected."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub access: Option<AiAccess>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiAccess {
    #[serde(rename = "revoked")]
    Revoked,
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "unresolved")]
    Unresolved,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiHandoff {
    pub reference: String,
    #[wire(format = "int64")]
    pub expires_at: i64,
}

impl std::fmt::Debug for AiHandoff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiHandoff").finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiHandoffRedeem {
    #[wire(max_length = 256)]
    pub reference: String,
}

impl std::fmt::Debug for AiHandoffRedeem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiHandoffRedeem").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSignInProgress {
    pub provider: String,
    pub state: AiSignInProgressState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AiSignInProgressState {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "connected")]
    Connected,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "cancelled")]
    Cancelled,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSignInStarted {
    pub flow: String,
    #[wire(description = "The provider's own page")]
    pub authorize_url: String,
    pub domain: String,
    #[wire(format = "int64")]
    pub expires_at: i64,
    #[wire(description = "For a device-code sign-in: the code the reader enters on the provider's page.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub user_code: Option<String>,
}

impl std::fmt::Debug for AiSignInStarted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiSignInStarted").finish_non_exhaustive()
    }
}

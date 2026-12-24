use serde::{Deserialize, Serialize};

use crate::types::OidcMethod;
use crate::wire::Wire;

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialInput {
    #[wire(description = "Kept encrypted on the server and never returned.")]
    #[wire(min_length = 1, max_length = 8192, write_only)]
    pub secret: String,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 60)]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 128,
        description = "Kavita only: the username the secret is the password for. The server trades both for the library's key and keeps only the key."
    )]
    pub username: Option<String>,
}

impl std::fmt::Debug for CredentialInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialInput").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialList {
    pub slots: Vec<CredentialSlot>,
    pub credentials: Vec<CredentialStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialSlot {
    pub kind: CredentialSlotKind,
    pub provider: String,
    pub method: CredentialSlotMethod,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialSlotKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "intelligence")]
    Intelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialSlotMethod {
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "oauth")]
    Oauth,
    #[serde(rename = "password_exchange")]
    PasswordExchange,
    #[serde(rename = "token")]
    Token,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "A secret the reader keeps in the vault, without its value.")]
pub struct CredentialStatus {
    #[wire(description = "Opaque. It stays the same when the secret is replaced.")]
    pub handle: String,
    pub kind: CredentialStatusKind,
    pub provider: String,
    pub method: CredentialStatusMethod,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub label: Option<String>,
    pub state: CredentialStatusState,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialStatusKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "intelligence")]
    Intelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialStatusMethod {
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "oauth")]
    Oauth,
    #[serde(rename = "password_exchange")]
    PasswordExchange,
    #[serde(rename = "token")]
    Token,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CredentialStatusState {
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "needs_relink")]
    NeedsRelink,
    #[serde(rename = "expired")]
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryAccount {
    #[wire(description = "The library's key.")]
    #[wire(pattern = "^[a-z0-9]{1,16}$")]
    pub id: String,
    #[wire(max_length = 80)]
    pub name: String,
    #[wire(description = "What the library calls the key, as a field label.")]
    pub credential: String,
    pub state: LibraryAccountState,
    #[wire(description = "The account's name there.")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub account: Option<String>,
    #[wire(description = "When it was linked, in seconds since 1970.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub linked_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum LibraryAccountState {
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "needs_relink")]
    NeedsRelink,
    #[serde(rename = "not_linked")]
    NotLinked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryAccounts {
    pub libraries: Vec<LibraryAccount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderSignIn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kavita: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub oidc: Option<OidcMethod>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub linked: Option<ReaderSignInLinked>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct ReaderSignInLinked {
    pub linked_at: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub signed_in_at: Option<i64>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppCreated {
    pub password: ReadingAppPassword,
    #[wire(description = "Shown once; never stored or returned again")]
    pub secret: String,
}

impl std::fmt::Debug for ReadingAppCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadingAppCreated").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppDownload {
    pub book_id: String,
    pub title: String,
    #[wire(format = "int64")]
    pub downloaded_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppList {
    pub passwords: Vec<ReadingAppPassword>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingAppPassword {
    pub id: String,
    pub label: String,
    #[wire(description = "The Basic username to give the reading app")]
    #[wire(pattern = "^wp-[a-z2-9]{10}$")]
    pub login: String,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub revoked_at: Option<i64>,
    #[wire(description = "Every book downloaded with this password")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub downloads: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub recent: Option<Vec<ReadingAppDownload>>,
}

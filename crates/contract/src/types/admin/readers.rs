use serde::{Deserialize, Serialize};

use crate::types::{ProviderId, UsageSummary};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCredential {
    pub kind: AdminCredentialKind,
    pub provider: String,
    pub state: AdminCredentialState,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminCredentialKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "intelligence")]
    Intelligence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AdminCredentialState {
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "needs_relink")]
    NeedsRelink,
    #[serde(rename = "expired")]
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminDevice {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminReader {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub signed_in: bool,
    pub devices: Vec<AdminDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub oidc_linked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub word_perch_account: Option<bool>,
    #[wire(
        description = "The secrets the reader keeps in the credential vault: which ones and their state, never a value or handle."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub credentials: Option<Vec<AdminCredential>>,
    #[wire(description = "`admin` for a reader who may also open administration (#341). Absent from an older server.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub role: Option<PersonRole>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
pub enum PersonRole {
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "reader")]
    Reader,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminRoleChange {
    pub role: PersonRole,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminReaders {
    pub readers: Vec<AdminReader>,
    #[serde(default)]
    #[wire(
        optional,
        default = "[]",
        description = "The names given with invitations to a new account that nobody has used and that still work, by name"
    )]
    pub invited: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: String,
    pub label: String,
    #[wire(description = "The key's last four characters")]
    pub hint: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub libraries: Option<Vec<String>>,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub expires_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub last_used_at: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, format = "int64")]
    pub revoked_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "false")]
    pub expired: Option<bool>,
    #[wire(description = "Requests logged in the last 90 days")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "0")]
    pub uses: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub recent: Option<Vec<ApiKeyUse>>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyCreated {
    pub key: ApiKey,
    #[wire(description = "Shown once; never stored or returned again")]
    #[wire(pattern = "^wpk_[A-Za-z0-9_-]{43}$")]
    pub secret: String,
}

impl std::fmt::Debug for ApiKeyCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiKeyCreated").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyInput {
    #[wire(min_length = 1, max_length = 60)]
    pub label: String,
    #[wire(description = "A reader's key takes any of the reader scopes; the owner's key takes admin alone")]
    #[wire(min_items = 1)]
    pub scopes: Vec<ApiKeyInputScopesItem>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        schema = r#"{"type": ["array", "null"], "maxItems": 50, "items": {"type": "string", "maxLength": 200}, "description": "A reader's key only: the libraries it may see; null for all"}"#
    )]
    pub libraries: Option<Vec<String>>,
    #[wire(description = "Null for a key that lasts until it is revoked")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 3650)]
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ApiKeyInputScopesItem {
    #[serde(rename = "library:read")]
    LibraryRead,
    #[serde(rename = "notes:read")]
    NotesRead,
    #[serde(rename = "notes:write")]
    NotesWrite,
    #[serde(rename = "progress:read")]
    ProgressRead,
    #[serde(rename = "admin")]
    Admin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyLibrary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyList {
    pub keys: Vec<ApiKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "[]")]
    pub libraries: Option<Vec<ApiKeyLibrary>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyUse {
    pub method: String,
    pub path: String,
    pub status: i64,
    #[wire(format = "int64")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CuratorGrant {
    pub id: String,
    pub name: String,
    pub curator: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CuratorGrantUpdate {
    pub curator: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "What members of a provider group may do. A reader in several groups gets everything any of them allows."
)]
pub struct GroupPermission {
    #[wire(max_length = 128)]
    pub group: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub libraries: Option<Vec<ProviderId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub download: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub upload: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub metadata: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub intelligence: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "The owner's identity provider, password sign-in and group permissions. Never holds the client secret."
)]
pub struct IdentitySetup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["environment", "admin", null]}"#
    )]
    pub source: Option<serde_json::Value>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub issuer: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub client_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub has_secret: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub role_claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub admin_groups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reader_groups: Option<Vec<String>>,
    pub redirect_uri: String,
    pub logout_uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Always true. It tells an older app that WordPerch sign-in can't be turned off."
    )]
    pub password_sign_in: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Always true, for the same older apps")]
    pub password_sign_in_forced: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub groups: Option<Vec<GroupPermission>>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentitySetupChange {
    pub issuer: String,
    pub client_id: String,
    #[wire(description = "Null keeps the kept secret; empty removes it")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub client_secret: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub role_claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub admin_groups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reader_groups: Option<Vec<String>>,
}

impl std::fmt::Debug for IdentitySetupChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdentitySetupChange").finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderInvitation {
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub code: String,
    #[wire(description = "UTC Unix seconds")]
    #[wire(format = "int64")]
    pub expires_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The username the code is for")]
    pub username: Option<String>,
}

impl std::fmt::Debug for ReaderInvitation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReaderInvitation").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "What the owner lets a reader do on top of what their library account allows. Omitted fields allow everything; libraries null means every library that account lists."
)]
pub struct ReaderPermissions {
    #[serde(default)]
    #[wire(optional, nullable, max_items = 1000)]
    pub libraries: Option<Vec<ProviderId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub download: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub upload: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub metadata: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub intelligence: Option<bool>,
    #[wire(description = "Requests sent to a model in any 24 hours; null for no limit")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 100_000)]
    pub daily_requests: Option<i64>,
    #[wire(description = "Requests sent to a model in any 30 days; null for no limit. Never below dailyRequests.")]
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 100_000)]
    pub monthly_requests: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReaderPermissionsPage {
    #[wire(format = "uuid")]
    pub reader: String,
    pub name: String,
    pub permissions: ReaderPermissions,
    pub libraries: Vec<ReaderPermissionsPageLibrariesItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub libraries_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub oidc_linked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub word_perch_account: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["owner", "groups", null], "description": "Who set these permissions; null for the default"}"#
    )]
    pub set_by: Option<serde_json::Value>,
    #[wire(description = "The provider groups named at the reader's last sign-in")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub groups: Option<Vec<String>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub usage: Option<UsageSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct ReaderPermissionsPageLibrariesItem {
    pub id: ProviderId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderUsage {
    pub reader: String,
    pub name: String,
    pub usage: UsageSummary,
}

use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct OidcMethod {
    #[wire(description = "What the owner calls their identity provider")]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SignInMethods {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub word_perch: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kavita: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub oidc: Option<OidcMethod>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "A Kavita API key, or a Kavita username and password that the server exchanges for the key once and does not keep."
)]
pub struct SignInRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub key: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 128)]
    pub username: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, format = "password", max_length = 256)]
    pub password: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, pattern = "^[A-Za-z0-9_-]{43}$")]
    pub invitation: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyPassword {
    #[wire(format = "password")]
    pub password: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyChallenge {
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub ticket: String,
    #[wire(schema = r#"{"type":"object","additionalProperties":true}"#)]
    pub options: serde_json::Value,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyFinish {
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub ticket: String,
    #[wire(schema = r#"{"type":"object","additionalProperties":true}"#)]
    pub credential: serde_json::Value,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountInvitationRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        min_length = 3,
        max_length = 64,
        description = "Left out for a reader who already has a username"
    )]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "An existing reader. One with a WordPerch account chooses a new password with the code; one without must also be signed in"
    )]
    pub reader_id: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountEnrollment {
    pub username: String,
    #[wire(format = "password", min_length = 15)]
    pub password: String,
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub invitation: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountLogin {
    pub username: String,
    #[wire(format = "password")]
    pub password: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "Exactly one of the current password and this device's administration secret proves who is asking"
)]
pub struct NewPasswordRequest {
    #[wire(format = "password", min_length = 15)]
    pub new_password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "password", description = "The password in use until now")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        format = "password",
        description = "The secret of a device trusted for administration, when the old password is forgotten"
    )]
    pub device_secret: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecovery {
    pub username: String,
    #[wire(format = "password", min_length = 15)]
    pub password: String,
    #[wire(pattern = "^[A-Za-z0-9_-]{43}$")]
    pub recovery_code: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryCode {
    #[wire(
        pattern = "^[A-Za-z0-9_-]{43}$",
        description = "Save this code once to recover the reader account"
    )]
    pub recovery_code: String,
}

impl std::fmt::Debug for AccountInvitationRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountInvitationRequest").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AccountLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountLogin").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AccountEnrollment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountEnrollment").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for NewPasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewPasswordRequest").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AccountRecovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountRecovery").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AccountRecoveryCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountRecoveryCode").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for PasskeyPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasskeyPassword").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for PasskeyChallenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasskeyChallenge").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for PasskeyFinish {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasskeyFinish").finish_non_exhaustive()
    }
}

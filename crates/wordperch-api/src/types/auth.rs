//! Wire types first used by the `auth` routes.

#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct OidcMethod {
    /// What the owner calls their identity provider
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SignInMethods {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kavita: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub oidc: Option<OidcMethod>,
}

/// A Kavita API key, or a Kavita username and password that the server exchanges for the key once and does not
/// keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SignInRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 128)]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "password", max_length = 256)]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, pattern = "^[A-Za-z0-9_-]{43}$")]
    pub invitation: Option<String>,
}

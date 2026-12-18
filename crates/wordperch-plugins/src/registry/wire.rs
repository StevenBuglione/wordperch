//! The registry's JSON: the index a registry serves (`wordperch-registry-1`) and what Admin and each reader's Settings
//! see, field for field as Kotlin's `PluginRegistries.kt` writes them (`tests/fixtures/plugins/wire.json`). Every
//! field is written, nulls included, as Ktor's `json()` does.

use serde::{Deserialize, Serialize};

/// The index a registry serves. Unknown fields are ignored so registries can add more (`RegistryIndex`).
#[derive(Debug, Clone, Deserialize)]
pub struct RegistryIndex {
    pub format: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub plugins: Vec<RegistryEntry>,
}

/// One package a registry lists (`RegistryEntry`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub publisher: String,
    pub plugin_api: ApiRange,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(rename = "package")]
    pub package: RegistryPackage,
    #[serde(default)]
    pub signature: Option<RegistrySignature>,
}

/// The plugin API versions a package works with, as `major.minor` (`ApiRange`).
#[derive(Debug, Clone, Deserialize)]
pub struct ApiRange {
    pub min: String,
    #[serde(default)]
    pub max: Option<String>,
}

/// Where a package is and what it is (`RegistryPackage`).
#[derive(Debug, Clone, Deserialize)]
pub struct RegistryPackage {
    pub url: String,
    pub sha256: String,
    pub size: i64,
}

/// A package's signature: the signing key's id and the ed25519 signature in base64 (`RegistrySignature`).
#[derive(Debug, Clone, Deserialize)]
pub struct RegistrySignature {
    pub key: String,
    pub ed25519: String,
}

/// One of a registry's keys, by id (`RegistryKeyOut`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryKeyOut {
    pub id: String,
    pub added_at: i64,
}

/// A registry the owner added (`RegistryOut`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryOut {
    pub id: String,
    pub label: String,
    pub url: String,
    pub keys: Vec<RegistryKeyOut>,
    pub added_at: i64,
}

/// Every registry, and how many of WordPerch's own keys are trusted for all of them (`RegistryList`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryList {
    pub registries: Vec<RegistryOut>,
    pub default_keys: usize,
}

/// What the owner sends to add a registry (`RegistryInput`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryInput {
    pub label: String,
    pub url: String,
    pub public_keys: Vec<String>,
}

/// One version a registry lists, with whether it may be installed here and why not (`ListingEntry`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListingEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub permissions: Vec<String>,
    pub new_permissions: Vec<String>,
    pub signed_by: Option<String>,
    pub compatible: bool,
    pub installed: Option<String>,
    pub action: String,
    pub problem: Option<String>,
}

/// What a registry lists now (`Listing`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub registry: RegistryOut,
    pub name: Option<String>,
    pub plugins: Vec<ListingEntry>,
}

/// The version the owner chose to install, and the permissions they saw (`InstallRequest`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallRequest {
    pub plugin: String,
    pub version: String,
    pub permissions: Vec<String>,
}

/// A registry plugin a reader may turn on (`ReaderPluginOut`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReaderPluginOut {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub permissions: Vec<String>,
    pub on: bool,
}

/// A reader's registry plugins (`ReaderPlugins`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReaderPlugins {
    pub plugins: Vec<ReaderPluginOut>,
}

/// A reader turning a plugin on or off (`ReaderPluginChange`).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderPluginChange {
    pub on: bool,
}

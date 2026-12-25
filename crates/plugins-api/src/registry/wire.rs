use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub plugins: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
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
    pub package: CatalogPackage,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiRange {
    pub min: String,
    #[serde(default)]
    pub max: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CatalogPackage {
    pub repository: String,
    pub digest: String,
    pub size: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryKeyOut {
    pub id: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryOut {
    pub id: String,
    pub label: String,
    pub url: String,
    pub keys: Vec<RegistryKeyOut>,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryList {
    pub registries: Vec<RegistryOut>,
    pub default_keys: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryInput {
    pub channel: Option<wordperch_contract::types::PluginChannel>,
    pub label: String,
    pub url: String,
    pub public_keys: Vec<String>,
    pub access: Option<wordperch_contract::types::PluginPullAccess>,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub registry: RegistryOut,
    pub name: Option<String>,
    pub plugins: Vec<ListingEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallRequest {
    pub plugin: String,
    pub version: String,
    pub permissions: Vec<String>,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReaderPlugins {
    pub plugins: Vec<ReaderPluginOut>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderPluginChange {
    pub on: bool,
}

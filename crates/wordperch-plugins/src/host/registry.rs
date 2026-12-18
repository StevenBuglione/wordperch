//! The host as the registries see it (`registry::Host`, slice 3): what is installed, the manifest rules, a package's
//! manifest and an install that approves exactly the listed permissions. The signature was checked before any of this
//! runs (`registry::Registries::install`).

use std::sync::Arc;

use wordperch_api::types::{PluginInfo, PluginStatus};

use super::{Host, HostError};
use crate::manifest::{API_MAJOR, API_MINOR, Manifest};
use crate::package::{self, InvalidPlugin};
use crate::registry::{self, Failure, Installed, ListingFields, PackageManifest};

/// The refusal the registry routes give each host error.
fn failure(error: HostError) -> Failure {
    match error {
        HostError::NotFound => Failure::new("plugin_not_found", 404, "That plugin isn't available."),
        HostError::Invalid(detail) => Failure::new("invalid_plugin_request", 422, &detail),
        HostError::Package(InvalidPlugin(detail)) => Failure::new("invalid_plugin", 422, &detail),
        HostError::Store(_) => Failure::new("storage_unavailable", 503, "The database didn't answer."),
        HostError::Io(_) => Failure::new("plugin_install_failed", 500, "The plugin couldn't be saved."),
    }
}

impl registry::Host for Host {
    type Info = PluginInfo;

    fn plugins(&self) -> Vec<Installed> {
        let listed = self.list().unwrap_or_else(|error| {
            (self.0.services.log)(&format!("plugin list for a registry failed: {error}"));
            Vec::new()
        });
        listed
            .into_iter()
            .map(|info| Installed {
                active: info.status == PluginStatus::Active,
                granted: info.granted.unwrap_or_default(),
                id: info.id,
                name: info.name,
                version: info.version,
                description: info.description,
                sha256: info.sha256,
            })
            .collect()
    }

    fn listing_problems(&self, listing: &ListingFields<'_>) -> Vec<String> {
        Manifest {
            id: listing.id.to_owned(),
            name: listing.name.to_owned(),
            version: listing.version.to_owned(),
            api: API_MAJOR,
            api_minor: API_MINOR,
            description: listing.description.to_owned(),
            author: listing.publisher.to_owned(),
            permissions: listing.permissions.to_vec(),
            settings: Vec::new(),
            main: None,
        }
        .problems()
    }

    fn manifest(&self, package: &[u8]) -> Result<PackageManifest, String> {
        let manifest = package::manifest(package).map_err(|InvalidPlugin(reason)| reason)?;
        Ok(PackageManifest {
            id: manifest.id,
            version: manifest.version,
            permissions: manifest.permissions,
        })
    }

    async fn install(&self, package: Vec<u8>, permissions: Vec<String>) -> Result<PluginInfo, Failure> {
        let installed = self.install(Arc::from(package)).await.map_err(failure)?;
        self.approve(&installed.id, &permissions).await.map_err(failure)
    }
}

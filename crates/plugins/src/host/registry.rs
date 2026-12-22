use std::sync::Arc;

use wordperch_contract::types::{PluginInfo, PluginStatus};

use super::{Host, HostError};
use crate::manifest::{API_MAJOR, API_MINOR, Manifest, SERVICE};
use crate::package::{self, InvalidPlugin};
use crate::registry::{self, Failure, Installed, ListingFields, PackageManifest};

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
            permissions: listing
                .permissions
                .iter()
                .filter(|asked| *asked != SERVICE)
                .cloned()
                .collect(),
            settings: Vec::new(),
            provides: Vec::new(),
            service: None,
            data: None,
            reads: Vec::new(),
            harness: None,
            voice: None,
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

    async fn install(&self, package: Vec<u8>, permissions: Vec<String>, reviewed: bool) -> Result<PluginInfo, Failure> {
        if reviewed {
            return self
                .install_reviewed(Arc::from(package), &permissions)
                .await
                .map_err(failure);
        }
        let installed = self.install(Arc::from(package)).await.map_err(failure)?;
        self.approve(&installed.id, &permissions).await.map_err(failure)
    }
}

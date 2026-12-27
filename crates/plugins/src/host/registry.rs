use std::sync::Arc;

use wordperch_contract::types::{PluginChangeHow, PluginInfo, PluginStatus};
use wordperch_core::language::Language;

use super::{Host, HostError, state};
use crate::asks::{Now, asks};
use crate::manifest::{API_MAJOR, API_MINOR, FOLDERS, Manifest, SERVICE};
use crate::package::{self, InvalidPlugin};
use crate::registry::{self, Consent, Failure, Installed, ListingFields, PackageManifest};
use crate::reviewed::developer_off;

pub(crate) const NEEDS_APPROVAL: &str = "update_needs_approval";

pub(crate) fn failure(error: HostError) -> Failure {
    match error {
        HostError::NotFound => Failure::new("plugin_not_found", 404, "That plugin isn't available."),
        HostError::Invalid(detail) => Failure::new("invalid_plugin_request", 422, &detail),
        HostError::Package(InvalidPlugin(detail)) if detail == developer_off(Language::English) => {
            Failure::new("developer_plugins_off", 422, &detail)
        }
        HostError::Package(InvalidPlugin(detail)) => Failure::new("invalid_plugin", 422, &detail),
        HostError::Store(_) => Failure::new("storage_unavailable", 503, "The database didn't answer."),
        HostError::Io(_) => Failure::new("plugin_install_failed", 500, "The plugin couldn't be saved."),
    }
}

impl Host {
    pub(crate) fn asked(&self, new: &Manifest, language: Language) -> Result<Vec<String>, HostError> {
        let Some(current) = self.manifest_of(&new.id) else {
            return Ok(Vec::new());
        };
        let granted = state::record(&self.0.services.store, &new.id)?.map_or_default(|record| record.granted);
        Ok(asks(
            &Now {
                manifest: &current,
                granted: &granted,
            },
            new,
            language,
        ))
    }

    pub(crate) fn asked_permissions(
        &self,
        id: &str,
        permissions: &[String],
        language: Language,
    ) -> Result<Vec<String>, HostError> {
        let Some(mut new) = self.manifest_of(id) else {
            return Ok(Vec::new());
        };
        permissions.clone_into(&mut new.permissions);
        self.asked(&new, language)
    }

    pub(crate) fn consented(&self, new: &Manifest, allow: bool) -> Result<Option<Failure>, HostError> {
        let asked = self.asked(new, Language::English)?;
        Ok((!allow && !asked.is_empty()).then(|| {
            let detail = format!("This version asks for more: {}.", asked.join("; "));
            Failure::new(NEEDS_APPROVAL, 409, &detail)
        }))
    }
}

impl registry::Host for Host {
    type Info = PluginInfo;

    fn installed_hash(&self, id: &str) -> Option<String> {
        self.info(id).ok().flatten().and_then(|item| item.sha256)
    }

    fn shipped(&self, id: &str) -> bool {
        self.installed_hash(id)
            .is_some_and(|hash| crate::reviewed::shipped(&hash))
    }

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
                .filter(|asked| ![SERVICE, FOLDERS].contains(&asked.as_str()))
                .cloned()
                .collect(),
            settings: Vec::new(),
            provides: Vec::new(),
            service: None,
            data: None,
            reads: Vec::new(),
            harness: None,
            voice: None,
            music: None,
            video: None,
            backup_storage: None,
            facts: None,
            folders: None,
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

    async fn install(
        &self,
        package: Vec<u8>,
        permissions: Vec<String>,
        reviewed: bool,
        consent: Consent,
    ) -> Result<PluginInfo, Failure> {
        let new = package::manifest(&package)
            .map_err(|InvalidPlugin(reason)| Failure::new("invalid_plugin", 422, &reason))?;
        if consent.how == PluginChangeHow::Automatic && !reviewed {
            return Err(Failure::new(
                "update_not_automatic",
                409,
                "Only plugins WordPerch reviewed update themselves.",
            ));
        }
        self.consented(&new, consent.allow)
            .map_err(failure)?
            .map_or(Ok(()), Err)?;
        self.replace(Arc::from(package), &permissions, reviewed, consent.how)
            .await
            .map_err(failure)
    }
}

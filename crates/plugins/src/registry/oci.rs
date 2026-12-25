use wordperch_artifacts::registry::{Problem, Reference, Registry, pin};
use wordperch_artifacts::sha256;
use wordperch_artifacts::signing::Keys;

use super::wire::{Catalog, CatalogEntry};
use super::{Failure, MAX_PACKAGE};

pub const CATALOG: &str = "application/vnd.wordperch.plugin.catalog.v1+json";
pub const BLOCKED: &str = "application/vnd.wordperch.plugin.blocked.v1+json";
const BLOCKED_TAG: &str = "blocked";
const WASM: &str = "application/wasm";
const WASM_CONFIG: &str = "application/vnd.wasm.config.v0+json";
const MAX_CATALOG: u64 = 1024 * 1024;
const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone)]
pub(super) struct Oci(Registry);

#[derive(Debug)]
pub(super) struct Opened {
    pub catalog: Catalog,
    pub channel: String,
    pub stamp: String,
    pub signed_by: String,
}

#[derive(Debug)]
pub(super) struct Download {
    pub package: Vec<u8>,
    pub sha256: String,
    pub signed_by: String,
}

#[derive(Debug)]
pub(super) struct BlockedList {
    pub body: Vec<u8>,
    pub signed_by: String,
}

impl Oci {
    pub(super) fn transport(&self) -> &Registry {
        &self.0
    }

    pub(super) fn private(pull: wordperch_artifacts::registry::PullAccess, ca: Option<&str>) -> Result<Self, Failure> {
        Registry::restricted(MAX_PACKAGE, pull, ca).map(Self).map_err(failure)
    }

    pub(super) fn new() -> Result<Self, Failure> {
        Registry::new(MAX_PACKAGE).map(Self).map_err(failure)
    }

    #[must_use]
    pub(super) fn allowing_loopback_http_for_tests(self) -> Self {
        Self(self.0.allowing_loopback_http_for_tests())
    }

    pub(super) fn address(text: &str) -> Option<Reference> {
        Registry::address(text)
    }

    pub(super) async fn catalog(&self, address: &str, keys: &Keys) -> Result<Opened, Failure> {
        let at = Self::address(address).ok_or_else(|| {
            Failure::new(
                "invalid_registry",
                422,
                "This registry's address isn't an OCI registry. Remove it and add its new address.",
            )
        })?;
        let refuse = |detail: &str| Failure::new("invalid_registry_index", 502, detail);
        let unreadable = || refuse("The registry's catalog isn't readable.");
        let artifact = self.0.open(&at).await.map_err(failure)?;
        let signed_by = artifact.signer(keys).await.map_err(failure)?.ok_or_else(|| {
            Failure::new(
                "registry_unsigned",
                422,
                "The registry's catalog isn't signed by a key you trust for it.",
            )
        })?;
        let layer = artifact.only_layer().ok_or_else(unreadable)?;
        if layer.media_type != CATALOG {
            return Err(refuse(
                "The registry's catalog is in a format this server doesn't know.",
            ));
        }
        let bytes = artifact.blob(layer, MAX_CATALOG).await.map_err(failure)?;
        let catalog: Catalog = serde_json::from_slice(&bytes).map_err(|_| unreadable())?;
        if catalog.plugins.len() > MAX_ENTRIES {
            return Err(refuse("The registry lists more than 500 packages."));
        }
        Ok(Opened {
            catalog,
            signed_by,
            channel: "catalog".into(),
            stamp: String::new(),
        })
    }

    pub(super) async fn blocked(&self, address: &str, keys: &Keys) -> Result<Option<BlockedList>, Failure> {
        let refuse = |detail: &str| Failure::new("block_list_refused", 422, detail);
        let at = Self::address(address)
            .and_then(|at| Self::address(&format!("{}/{}:{BLOCKED_TAG}", at.registry(), at.repository())))
            .ok_or_else(|| refuse("The registry's address isn't valid."))?;
        let artifact = match self.0.open(&at).await {
            Err(Problem::Answered(404)) => return Ok(None),
            opened => opened.map_err(failure)?,
        };
        let signed_by = artifact
            .signer(keys)
            .await
            .map_err(failure)?
            .ok_or_else(|| refuse("The block list isn't signed by a key you trust for this registry."))?;
        let layer = artifact
            .only_layer()
            .filter(|layer| layer.media_type == BLOCKED)
            .ok_or_else(|| refuse("The block list is in a format this server doesn't know."))?;
        let body = artifact.blob(layer, MAX_CATALOG).await.map_err(failure)?;
        Ok(Some(BlockedList { body, signed_by }))
    }

    pub(super) async fn package(&self, address: &str, entry: &CatalogEntry, keys: &Keys) -> Result<Download, Failure> {
        let invalid = || Failure::new("invalid_listing", 422, "The package address isn't valid.");
        let at = Self::address(address)
            .and_then(|at| pin(&at, &entry.package.repository, &entry.package.digest))
            .ok_or_else(invalid)?;
        let artifact = self.0.open(&at).await.map_err(failure)?;
        let signed_by = artifact.signer(keys).await.map_err(failure)?.ok_or_else(|| {
            Failure::new(
                "package_unsigned",
                422,
                "The package isn't signed by a key you trust for this registry. Nothing was installed.",
            )
        })?;
        let mislabelled = || {
            Failure::new(
                "invalid_plugin",
                422,
                "The package isn't a WebAssembly component in the OCI format. Nothing was installed.",
            )
        };
        let layer = artifact.only_layer().ok_or_else(mislabelled)?;
        if artifact.config_type() != WASM_CONFIG || layer.media_type != WASM {
            return Err(mislabelled());
        }
        let limit = u64::try_from(entry.package.size).unwrap_or(0).min(MAX_PACKAGE);
        let package = artifact.blob(layer, limit).await.map_err(failure)?;
        Ok(Download {
            sha256: sha256(&package),
            package,
            signed_by,
        })
    }
}

pub(super) fn failure(problem: Problem) -> Failure {
    let (code, status) = match problem {
        Problem::NoAnswer | Problem::Answered(_) | Problem::SignIn => ("registry_unreachable", 502),
        Problem::TooLarge => ("registry_too_large", 502),
        Problem::Unreadable => ("invalid_registry_index", 502),
        Problem::Tampered => {
            let detail = format!("{} Nothing was installed.", problem.message());
            return Failure::new("package_tampered", 422, &detail);
        }
    };
    Failure::new(code, status, &problem.message())
}

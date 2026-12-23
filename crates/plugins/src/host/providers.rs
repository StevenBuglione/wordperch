use super::{Arc, Host, Path};
use crate::library_provider::{Remote, WasmLibraryProvider};
use crate::manifest::MODIFY;

pub(super) const PIN: &str = "providerDigest";

impl Host {
    pub async fn open_provider(&self, id: &str, base: &str, ca: Option<&Path>) -> Option<WasmLibraryProvider> {
        let approved = self.approved(id).ok()?;
        let package = approved.package();
        if !package.provider() {
            return None;
        }
        let digest = package.sha256.clone();
        let weak = Arc::downgrade(&self.0);
        let name = id.to_owned();
        let still = Arc::new(move || {
            weak.upgrade()
                .and_then(|inner| Self(inner).approved(&name).ok())
                .is_some_and(|now| now.package().sha256 == digest)
        });
        let writable = package.manifest.permissions.iter().any(|p| p == MODIFY);
        let remote = Remote::new(base, ca, writable, still)?.with_queries(package.manifest.reads.clone());
        WasmLibraryProvider::connect(self.0.engine.clone(), approved.component(), remote).await
    }
}

use super::{Arc, Host, Package, Path, blocker, state};
use crate::library_provider::{Remote, WasmLibraryProvider};
use crate::manifest::MODIFY;

pub(super) const PIN: &str = "providerDigest";

impl Host {
    fn approved_provider(&self, id: &str) -> Option<Package> {
        let (_, package) = self.valid(id)?;
        let record = state::record(&self.0.services.store, id).ok()??;
        if !package.provider()
            || record.setting(PIN) != Some(package.sha256.as_str())
            || blocker(&package.manifest, Some(&record)).is_some()
        {
            return None;
        }
        Some(package)
    }
    pub async fn open_provider(&self, id: &str, base: &str, ca: Option<&Path>) -> Option<WasmLibraryProvider> {
        let package = self.approved_provider(id)?;
        let digest = package.sha256;
        let weak = Arc::downgrade(&self.0);
        let name = id.to_owned();
        let approved = Arc::new(move || {
            weak.upgrade()
                .and_then(|inner| Host(inner).approved_provider(&name))
                .is_some_and(|active| active.sha256 == digest)
        });
        let writable = package.manifest.permissions.iter().any(|p| p == MODIFY);
        let remote = Remote::new(base, ca, writable, approved)?;
        WasmLibraryProvider::connect(self.0.engine.clone(), package.component, remote).await
    }
}

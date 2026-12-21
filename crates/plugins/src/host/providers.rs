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
            || blocker(
                &package,
                Some(&record),
                self.developer().is_ok_and(|setting| setting.on),
            )
            .is_some()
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
        let remote = Remote::new(base, ca, writable, approved)?.with_queries(package.manifest.reads);
        WasmLibraryProvider::connect(self.0.engine.clone(), package.component, remote).await
    }
}

const BUNDLED: &[u8] = include_bytes!("../../../../plugins/kavita/wordperch-kavita.wasm");

impl Host {
    pub async fn open_bundled(&self, base: &str, ca: Option<&Path>) -> Option<WasmLibraryProvider> {
        let package = self
            .0
            .bundled
            .get_or_try_init(|| async {
                let engine = self.0.engine.clone();
                tokio::task::spawn_blocking(move || bundled(&engine))
                    .await
                    .map_err(|_| ())?
            })
            .await
            .ok()?;
        let writable = package.manifest.permissions.iter().any(|p| p == MODIFY);
        let remote = Remote::new(base, ca, writable, Arc::new(|| true))?.with_queries(package.manifest.reads.clone());
        WasmLibraryProvider::connect(self.0.engine.clone(), package.component.clone(), remote).await
    }
}

fn bundled(engine: &wasmtime::Engine) -> Result<Package, ()> {
    let package = crate::package::read(engine, BUNDLED, false).map_err(|_| ())?;
    if package.manifest.id != "wordperch-kavita" || !package.provider() || !crate::reviewed::shipped(&package.sha256) {
        return Err(());
    }
    Ok(package)
}

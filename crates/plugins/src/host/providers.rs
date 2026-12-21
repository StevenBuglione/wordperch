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
        let queries: &[&str] = match digest.as_str() {
            "c6d750aadf2c550db58e05f1978640e6b376c3500f8addf0e0d68ec277d448b5" => &["api/graphql", "api/v2/version"],
            _ => &[],
        };
        let weak = Arc::downgrade(&self.0);
        let name = id.to_owned();
        let approved = Arc::new(move || {
            weak.upgrade()
                .and_then(|inner| Host(inner).approved_provider(&name))
                .is_some_and(|active| active.sha256 == digest)
        });
        let writable = package.manifest.permissions.iter().any(|p| p == MODIFY);
        let remote = Remote::new(base, ca, writable, approved)?.with_queries(queries);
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
        let remote = Remote::new(base, ca, writable, Arc::new(|| true))?
            .with_queries(&["api/Series/v2", "api/ReadingList/lists"]);
        WasmLibraryProvider::connect(self.0.engine.clone(), package.component.clone(), remote).await
    }
}

fn bundled(engine: &wasmtime::Engine) -> Result<Package, ()> {
    let package = crate::package::read(engine, BUNDLED, false).map_err(|_| ())?;
    if package.manifest.id != "wordperch-kavita"
        || !package.provider()
        || package.sha256 != "a3e7035c91ef19532a90606944a0f102b432e6b1e3a1d2411b6549ed3e95cd0b"
    {
        return Err(());
    }
    Ok(package)
}

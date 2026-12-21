use super::{
    Capability, ContentReceipt, ContentSink, LibraryFailure, LibraryPlugin, Remote, State, WasmLibraryProvider,
    library_types, listing,
};
use sha2::{Digest as _, Sha256};
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use wasmtime::{
    Engine,
    component::{Component, HasSelf, Linker},
};
use wordperch_library_provider_api::{CatalogChange, ChangePage, ReadingList};

pub(super) fn list(l: library_types::ReadingList) -> ReadingList {
    ReadingList {
        id: l.id,
        title: l.title,
        item_count: l.item_count,
        promoted: l.promoted,
        owner: l.owner,
    }
}

pub(super) fn changes(page: library_types::ChangePage) -> ChangePage {
    ChangePage {
        changes: page
            .rows
            .into_iter()
            .map(|row| match row {
                library_types::Change::Changed(item) => CatalogChange::Changed(listing(item)),
                library_types::Change::Removed(id) => CatalogChange::Removed(id),
            })
            .collect(),
        cursor: page.cursor,
        has_more: page.has_more,
    }
}

pub(super) async fn drain(
    mut received: mpsc::Receiver<Vec<u8>>,
    sink: &mut dyn ContentSink,
    limit: u64,
) -> Result<ContentReceipt, LibraryFailure> {
    let mut sha = Sha256::new();
    let mut bytes = 0_u64;
    while let Some(chunk) = received.recv().await {
        bytes = bytes.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if bytes > limit {
            return Err(LibraryFailure::TOO_LARGE);
        }
        sha.update(&chunk);
        sink.write(&chunk).await?;
    }
    Ok(ContentReceipt {
        bytes,
        sha256: wordperch_crypto::tokens::to_hex(&sha.finalize()),
        declared_bytes: None,
    })
}

fn linker(engine: &Engine, component: &Component) -> wasmtime::Result<Linker<State>> {
    let mut linker = Linker::new(engine);
    LibraryPlugin::add_to_linker::<_, HasSelf<State>>(&mut linker, |s| s)?;
    super::world::LibraryPluginPre::new(linker.instantiate_pre(component)?)?;
    Ok(linker)
}

impl WasmLibraryProvider {
    pub(super) fn require(&self, feature: Capability) -> Result<(), LibraryFailure> {
        if self.capabilities.contains(&feature) {
            Ok(())
        } else {
            Err(LibraryFailure::UNSUPPORTED)
        }
    }
    pub(crate) fn supported(engine: &Engine, component: &Component) -> bool {
        component
            .component_type()
            .imports(engine)
            .all(|(name, _)| super::IMPORTS.contains(&name))
            && linker(engine, component).is_ok()
    }
    pub(crate) async fn connect(engine: Engine, component: Component, remote: Remote) -> Option<Self> {
        let linker = linker(&engine, &component).ok()?;
        let mut provider = Self {
            engine,
            linker,
            component,
            remote: Some(remote),
            upstream: None,
            live: Arc::new(Mutex::new(None)),
            capabilities: Vec::new(),
        };
        let caps = tokio::time::timeout(super::CALL_TIMEOUT, provider.negotiate())
            .await
            .ok()??;
        provider.capabilities = caps;
        Some(provider)
    }
    async fn negotiate(&self) -> Option<Vec<Capability>> {
        let _permit = super::transport::CAPACITY.acquire().await.ok()?;
        let mut live = self.fresh().await.ok()?;
        if live
            .plugin
            .wordperch_plugin_library_provider()
            .call_contract_version(&mut live.store)
            .await
            .ok()?
            != 1
        {
            return None;
        }
        let caps = live
            .plugin
            .wordperch_plugin_library_provider()
            .call_capabilities(&mut live.store)
            .await
            .ok()?;
        let mut accepted = Vec::new();
        for cap in caps {
            let feature = match cap {
                library_types::Capability::Changes => Capability::ChangeFeed,
                library_types::Capability::ReadingLists => Capability::ReadingLists,
                library_types::Capability::ProgressWrite => Capability::ProgressWrite,
            };
            if accepted.contains(&feature) {
                return None;
            }
            accepted.push(feature);
        }
        Some(accepted)
    }
}

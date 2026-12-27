use super::{
    Capability, ContentReceipt, ContentSink, LibraryFailure, Remote, WasmLibraryProvider, library_types, listing, ready,
};
use sha2::{Digest as _, Sha256};
use std::sync::Arc;
use tokio::sync::mpsc;
use wasmtime::{Engine, component::Component};
use wordperch_library_provider_api::{CatalogChange, ChangePage, Part, ReadingList, Span};

use super::Permit;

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

impl WasmLibraryProvider {
    pub(super) async fn some_of(&self, link: &str, book: &str, span: Span) -> Result<Part, LibraryFailure> {
        if self.remote.is_none() {
            return Err(LibraryFailure::UNSUPPORTED);
        }
        let most = i64::try_from(span.most()).map_err(|_| LibraryFailure::TOO_LARGE)?;
        let (sender, received) = mpsc::channel::<Vec<u8>>(1);
        let mut bytes = Vec::new();
        let call = self.run(
            link,
            Permit::Part(book, span),
            Some(sender),
            async |store, provider, link| {
                let receipt = provider.call_content(&mut *store, link, book, most).await?;
                let placed = store.data().request.as_ref().and_then(|request| request.placed);
                Ok(receipt.map(|_| placed))
            },
        );
        let (placed, drained) = tokio::try_join!(call, drain(received, &mut bytes, span.most()))?;
        let placed = placed.ok_or(LibraryFailure::UNSUPPORTED)?;
        if drained.bytes != placed.size {
            return Err(LibraryFailure::INCOMPLETE);
        }
        Ok(Part { placed, bytes })
    }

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
            && ready(engine, component).is_ok()
    }
    pub(crate) async fn unconnected(engine: Engine, component: &Component) -> Option<Self> {
        let ready = ready(&engine, component).ok()?;
        let mut provider = Self {
            engine,
            ready,
            remote: None,
            upstream: None,
            live: Arc::default(),
            capabilities: Vec::new(),
        };
        let caps = tokio::time::timeout(super::CALL_TIMEOUT, provider.negotiate())
            .await
            .ok()??;
        provider.capabilities = caps;
        Some(provider)
    }
    pub(crate) fn connected(&self, remote: Remote) -> Self {
        Self {
            engine: self.engine.clone(),
            ready: self.ready.clone(),
            remote: Some(remote),
            upstream: None,
            live: Arc::default(),
            capabilities: self.capabilities.clone(),
        }
    }
    async fn negotiate(&self) -> Option<Vec<Capability>> {
        let _permit = super::transport::CAPACITY.acquire().await.ok()?;
        let mut live = self.fresh().await.ok()?;
        if live
            .guests
            .library
            .wordperch_plugin_library_provider()
            .call_contract_version(&mut live.store)
            .await
            .ok()?
            != 1
        {
            return None;
        }
        let caps = live
            .guests
            .library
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

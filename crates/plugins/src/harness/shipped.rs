use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::OnceCell;
use wordperch_contract::types::PluginChangeHow;
use wordperch_harness_api::{Fault, Harness as _, HarnessSpec, Harnesses, Loaded, OperationKind, Pending, Supplied};
use wordperch_store::{DATABASE_FILE, Store};

use super::Translator;
use crate::host::{Host, Options};
use crate::imports::Services;
use crate::manifest::Manifest;
use crate::shelf::Shelf;

#[derive(Debug)]
struct Scratch {
    folder: PathBuf,
    host: Host,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

fn scratch() -> Option<Scratch> {
    let folder = std::env::temp_dir().join(format!("wordperch-shelf-{}", wordperch_store::uuid().ok()?));
    std::fs::create_dir_all(&folder).ok()?;
    let opened = || {
        wordperch_store::migrate(&folder, &folder.join("assets")).ok()?;
        let store = Store::open(folder.join(DATABASE_FILE)).ok()?;
        let services = Services::new(Arc::new(store)).ok()?;
        Host::new(folder.join("plugins"), services, Options::default()).ok()
    };
    let host = opened();
    if host.is_none() {
        drop(std::fs::remove_dir_all(&folder));
    }
    Some(Scratch { host: host?, folder })
}

#[derive(Debug)]
pub struct Shelved {
    shelf: Shelf,
    scratch: OnceCell<Scratch>,
}

impl Shelved {
    pub const fn new(shelf: Shelf) -> Self {
        Self {
            shelf,
            scratch: OnceCell::const_new(),
        }
    }

    async fn host(&self) -> Result<&Host, Fault> {
        let made = || async { tokio::task::spawn_blocking(scratch).await.ok().flatten() };
        let scratch = self
            .scratch
            .get_or_try_init(|| async { made().await.ok_or(Fault::Unloaded) });
        scratch.await.map(|scratch| &scratch.host)
    }

    async fn install(&self, host: &Host, program: &str) -> Result<(), Fault> {
        let (stock, wanted) = (self.shelf.clone(), program.to_owned());
        let find = move || {
            let packages = stock.packages().ok()?;
            packages.into_iter().find(|one| one.connects() == Some(&wanted))
        };
        let shelved = tokio::task::spawn_blocking(find).await.ok().flatten();
        let shelved = shelved.ok_or(Fault::Unloaded)?;
        let installed = host.replace(
            Arc::clone(&shelved.bytes),
            &shelved.manifest.permissions,
            true,
            PluginChangeHow::Owner,
        );
        installed.await.map(drop).map_err(|_| Fault::Unloaded)
    }
}

impl Harnesses for Shelved {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        Box::pin(async move {
            let host = self.host().await?;
            if let Ok(ready) = host.harness(program).await {
                return Ok(ready);
            }
            Box::pin(self.install(host, program)).await?;
            host.harness(program).await
        })
    }
}

pub(crate) async fn loaded(
    manifest: Manifest,
    spec: HarnessSpec,
    translator: Translator,
) -> Result<Arc<Loaded>, Fault> {
    let support = translator.support().await?;
    let launched = support.operations.iter().all(|operation| match operation {
        OperationKind::Task => spec.task.is_some(),
        OperationKind::Conversation => spec.conversation.is_some(),
        OperationKind::Account => spec.account.is_some(),
        OperationKind::Models => true,
    });
    let promised = spec.supply.as_ref().is_none_or(|supply| {
        let account = spec.account.is_none() || support.operations.contains(&OperationKind::Account);
        account && supply.tasks.iter().all(|task| support.tasks.contains(task))
    });
    if !launched || !promised {
        return Err(Fault::Unloaded);
    }
    Ok(Arc::new(Loaded {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        spec,
        support,
        harness: Arc::new(translator),
    }))
}

#[derive(Debug)]
pub struct Installed {
    host: Option<Host>,
}

impl Installed {
    pub const fn new(host: Option<Host>) -> Self {
        Self { host }
    }
}

impl Harnesses for Installed {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        Box::pin(async move {
            match &self.host {
                Some(host) => host.harness(program).await,
                None => Err(Fault::Unloaded),
            }
        })
    }

    fn supplied(&self) -> Vec<Arc<Supplied>> {
        self.host.as_ref().map_or_default(Host::supplied_programs)
    }

    fn connected(&self) -> Option<Vec<String>> {
        Some(self.host.as_ref().map_or_default(Host::connected_programs))
    }
}

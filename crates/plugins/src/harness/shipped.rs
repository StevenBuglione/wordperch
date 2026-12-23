use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::{Mutex, OnceCell};
use wordperch_harness_api::{Fault, Harness as _, HarnessSpec, Harnesses, Loaded, OperationKind, Pending, Supplied};
use wordperch_plugins_api::host::VoiceFormat;

use super::{Bounds, Translator};
use crate::host::Host;
use crate::manifest::Manifest;
use crate::package;
use crate::shelf::Shelf;

#[derive(Debug)]
pub struct Shelved {
    shelf: Shelf,
    loaded: Mutex<HashMap<String, Arc<Loaded>>>,
}

impl Shelved {
    pub fn new(shelf: Shelf) -> Self {
        Self {
            shelf,
            loaded: Mutex::default(),
        }
    }

    async fn load(&self, program: &str) -> Result<Arc<Loaded>, Fault> {
        let (stock, wanted) = (self.shelf.clone(), program.to_owned());
        let read = tokio::task::spawn_blocking(move || {
            let packages = stock.packages().ok()?;
            let shelved = packages.into_iter().find(|one| one.connects() == Some(&wanted))?;
            let engine = crate::engine::engine().ok()?;
            let mut package = package::read(&engine, &shelved.bytes, false).ok()?;
            let spec = package.manifest.harness.take()?;
            let translator = Translator::of(engine, &package.component, Bounds::default()).ok()?;
            Some((package.manifest, spec, translator))
        });
        let (manifest, spec, translator) = read.await.ok().flatten().ok_or(Fault::Unloaded)?;
        loaded(manifest, spec, translator).await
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

impl Harnesses for Shelved {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        Box::pin(async move {
            let mut held = self.loaded.lock().await;
            if let Some(ready) = held.get(program) {
                return Ok(Arc::clone(ready));
            }
            let ready = self.load(program).await?;
            held.insert(program.to_owned(), Arc::clone(&ready));
            Ok(ready)
        })
    }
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

const REALTIME: &[u8] = include_bytes!("../../../../plugins/voice-agents/realtime/wordperch-realtime.wasm");
static FORMAT: OnceCell<VoiceFormat> = OnceCell::const_new();

fn format() -> Option<VoiceFormat> {
    let engine = crate::engine::engine().ok()?;
    let package = package::read(&engine, REALTIME, false).ok()?;
    let spec = package.manifest.voice?;
    if !crate::reviewed::shipped(&package.sha256) {
        return None;
    }
    let translator = Translator::of(engine, &package.component, Bounds::default()).ok()?;
    Some(VoiceFormat {
        plugin: package.manifest.id,
        version: package.manifest.version,
        harness: Arc::new(translator),
        spec,
    })
}

pub async fn realtime() -> Option<VoiceFormat> {
    let loading = || async {
        let format = tokio::task::spawn_blocking(format).await;
        format.ok().flatten().ok_or(())
    };
    FORMAT.get_or_try_init(loading).await.ok().cloned()
}

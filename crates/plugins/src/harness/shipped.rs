use std::sync::{Arc, LazyLock};

use tokio::sync::OnceCell;
use wordperch_harness_api::{Fault, Harness as _, HarnessSpec, Harnesses, Loaded, OperationKind, Pending, Supplied};
use wordperch_plugins_api::host::VoiceFormat;

use super::{Bounds, Translator};
use crate::host::Host;
use crate::manifest::Manifest;
use crate::package;

const PACKAGES: [(&str, &[u8]); 3] = [
    (
        "opencode",
        include_bytes!("../../../../plugins/harnesses/opencode/wordperch-opencode.wasm"),
    ),
    (
        "codex",
        include_bytes!("../../../../plugins/harnesses/codex/wordperch-codex.wasm"),
    ),
    (
        "claude",
        include_bytes!("../../../../plugins/harnesses/claude/wordperch-claude.wasm"),
    ),
];

#[derive(Debug, Default)]
pub struct Shipped {
    loaded: [OnceCell<Arc<Loaded>>; PACKAGES.len()],
}

static SHARED: LazyLock<Arc<Shipped>> = LazyLock::new(Arc::default);

impl Shipped {
    pub fn shared() -> Arc<Self> {
        Arc::clone(&SHARED)
    }
}

fn load(program: &str, bytes: &[u8]) -> Option<(Manifest, HarnessSpec, Translator)> {
    let engine = crate::engine::engine().ok()?;
    let package = package::read(&engine, bytes, false).ok()?;
    let mut manifest = package.manifest;
    let spec = manifest.harness.take().filter(|spec| spec.program == program)?;
    if !crate::reviewed::shipped(&package.sha256) {
        return None;
    }
    let translator = Translator::of(engine, &package.component, Bounds::default()).ok()?;
    Some((manifest, spec, translator))
}

async fn shipped(program: &'static str, bytes: &'static [u8]) -> Result<Arc<Loaded>, Fault> {
    let loading = tokio::task::spawn_blocking(move || load(program, bytes));
    let (manifest, spec, translator) = loading.await.ok().flatten().ok_or(Fault::Unloaded)?;
    loaded(manifest, spec, translator).await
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
        spec,
        support,
        harness: Arc::new(translator),
    }))
}

impl Harnesses for Shipped {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        Box::pin(async move {
            let (cell, (name, bytes)) = self
                .loaded
                .iter()
                .zip(PACKAGES)
                .find(|(_, (name, _))| *name == program)
                .ok_or(Fault::Unloaded)?;
            cell.get_or_try_init(|| shipped(name, bytes)).await.map(Arc::clone)
        })
    }
}

#[derive(Debug)]
pub struct Installed {
    shipped: Arc<Shipped>,
    host: Option<Host>,
}

impl Installed {
    pub fn new(host: Option<Host>) -> Self {
        Self {
            shipped: Shipped::shared(),
            host,
        }
    }
}

impl Harnesses for Installed {
    fn find<'a>(&'a self, program: &'a str) -> Pending<'a, Arc<Loaded>> {
        match &self.host {
            Some(host) if PACKAGES.iter().all(|(name, _)| *name != program) => Box::pin(host.harness(program)),
            _ => self.shipped.find(program),
        }
    }

    fn supplied(&self) -> Vec<Arc<Supplied>> {
        self.host.as_ref().map_or_default(Host::supplied_programs)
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

use std::sync::{Arc, LazyLock};

use tokio::sync::OnceCell;
use wordperch_harness_api::{Fault, Harness as _, HarnessSpec, Harnesses, Loaded, OperationKind, Pending};

use super::{Bounds, Translator};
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

async fn loaded(program: &'static str, bytes: &'static [u8]) -> Result<Arc<Loaded>, Fault> {
    let loading = tokio::task::spawn_blocking(move || load(program, bytes));
    let (manifest, spec, translator) = loading.await.ok().flatten().ok_or(Fault::Unloaded)?;
    let support = translator.support().await?;
    let launched = support.operations.iter().all(|operation| match operation {
        OperationKind::Task => spec.task.is_some(),
        OperationKind::Conversation => spec.conversation.is_some(),
        OperationKind::Account => spec.account.is_some(),
        OperationKind::Models => true,
    });
    if !launched {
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
            cell.get_or_try_init(|| loaded(name, bytes)).await.map(Arc::clone)
        })
    }
}

use std::sync::Arc;

use tokio::sync::OnceCell;
use wordperch_harness_api::{Fault, Harnesses, Loaded, Pending};

use super::{Bounds, Translator};
use crate::package;

const PACKAGES: [(&str, &[u8]); 1] = [(
    "opencode",
    include_bytes!("../../../../plugins/harnesses/opencode/wordperch-opencode.wasm"),
)];

#[derive(Debug, Default)]
pub struct Shipped {
    loaded: [OnceCell<Arc<Loaded>>; PACKAGES.len()],
}

fn load(program: &str, bytes: &[u8]) -> Option<Loaded> {
    let engine = crate::engine::engine().ok()?;
    let package = package::read(&engine, bytes, false).ok()?;
    let spec = package.manifest.harness.filter(|spec| spec.program == program)?;
    if !crate::reviewed::shipped(&package.sha256) {
        return None;
    }
    let translator = Translator::of(engine, &package.component, Bounds::default()).ok()?;
    Some(Loaded {
        id: package.manifest.id,
        name: package.manifest.name,
        protocol: spec.protocol,
        harness: Arc::new(translator),
    })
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
            let loaded = cell.get_or_try_init(|| async move {
                let loading = tokio::task::spawn_blocking(move || load(name, bytes));
                loading.await.ok().flatten().map(Arc::new).ok_or(Fault::Unloaded)
            });
            loaded.await.map(Arc::clone)
        })
    }
}

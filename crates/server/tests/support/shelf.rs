use std::path::Path;
use std::sync::Arc;

use wordperch_harness_api::Harnesses;
use wordperch_plugins::harness::Shelved;
use wordperch_plugins::shelf::Shelf;

pub(crate) fn harnesses() -> Arc<dyn Harnesses> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf");
    Arc::new(Shelved::new(Shelf::new(Some(folder), &[])))
}

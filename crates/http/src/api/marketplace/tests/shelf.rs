use std::path::Path;

use wordperch_plugins_api::market::ShelfSource;

pub(in crate::api) fn repository() -> ShelfSource {
    ShelfSource {
        folder: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf")),
        turned_on: Vec::new(),
    }
}

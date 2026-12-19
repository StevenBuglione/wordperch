use workspace_hack as _;

mod bundle;
pub mod enrichments;
pub mod grants;
pub mod jobs;
pub mod metadata;
pub mod notes;
pub mod search;
mod service;

use rusqlite::Connection;
use wordperch_store::Result;

pub use wordperch_core::reading::shared::is_uuid;

pub fn sweep(db: &Connection, now: i64) -> Result<()> {
    jobs::expire(db, now)?;
    metadata::expire(db, now)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Study;

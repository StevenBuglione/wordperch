use workspace_hack as _;

mod bundle;
pub mod enrichments;
pub mod grants;
pub mod jobs;
pub mod metadata;
pub mod notes;

use rusqlite::Connection;
use wordperch_accounts::Result;

pub use wordperch_domain::reading::shared::is_uuid;

pub fn sweep(db: &Connection, now: i64) -> Result<()> {
    jobs::expire(db, now)?;
    metadata::expire(db, now)
}

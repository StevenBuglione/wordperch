use workspace_hack as _;

pub use wordperch_core::reading::shared::is_uuid;

pub mod bundle;
#[cfg(feature = "contract")]
pub mod contract;
pub mod enrichments;
pub mod grants;
pub mod jobs;
pub mod metadata;
pub mod notes;
pub mod reading;
pub mod search;

use wordperch_core::db::Db;

pub trait Common<D: Db> {
    fn sweep(db: &D::Conn, now: i64) -> Result<(), D::Failure>;
}

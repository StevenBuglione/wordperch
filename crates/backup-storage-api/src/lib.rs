use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
mod storage;

pub use storage::{FOLDER, Failure, MOST_LISTED, MOST_PARTS, PART, Page, Pending, Place, Storage, Stored, Upload};

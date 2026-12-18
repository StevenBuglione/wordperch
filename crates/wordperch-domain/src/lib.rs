//! Pure WordPerch rules: anchors, coverage, edition maps, the spoiler fence, shelves, statistics, study scheduling and quality. No IO but the system's time-zone database, and no async runtime.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod intelligence;
pub mod java;
pub mod kotlin;
pub mod kotlinx;
pub mod reading;
pub mod thrown;

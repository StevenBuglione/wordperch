//! Study jobs and notes, and metadata enrichment, read and written in the shared SQLite database exactly as the Kotlin
//! server does (`study/` and `metadata/`).
//!
//! Every function is synchronous and runs inside one [`wordperch_store::Store`] read or write. Work that needs a
//! model (making a question, enriching a book) stays in Kotlin; these are the rows it leaves: reading them, cancelling
//! or retrying them, and the sweep that settles abandoned ones.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

mod bundle;
pub mod enrichments;
pub mod grants;
pub mod jobs;
pub mod metadata;
pub mod notes;

use rusqlite::Connection;
use wordperch_accounts::Result;

/// Kotlin's `uuidFormat`: lower-case hexadecimal in the 8-4-4-4-12 groups.
pub use wordperch_domain::reading::shared::is_uuid;

/// The expiry sweep Kotlin runs at start and every minute (`Main.kt`), less its AI receipts (the front door runs
/// `wordperch_intelligence::gate::expire_receipts` in the same transaction): expired study and
/// metadata jobs go, and runs whose lease ran out fail with their outcome unknown. Running it in both servers is safe:
/// each step is idempotent.
pub fn sweep(db: &Connection, now: i64) -> Result<()> {
    jobs::expire(db, now)?;
    metadata::expire(db, now)
}

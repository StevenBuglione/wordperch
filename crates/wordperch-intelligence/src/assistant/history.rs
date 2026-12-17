//! Clearing what a reader asked (Kotlin `Library.clearAskHistory`), in one transaction once they're still signed in.

use rusqlite::Connection;
use wordperch_accounts::Result;

/// The rows `clearAskHistory` deletes: the reader's finished model work, their voice bookmark turns and their Ask
/// history. Kotlin also deletes the unfinished work of the study tickets it drops from its own memory; the caller asks
/// Kotlin to drop those first (hook `study`), and a run Kotlin started keeps its row until it settles.
pub fn clear_history(db: &Connection, principal: &str) -> Result<()> {
    db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND finished_at IS NOT NULL",
        [principal],
    )?;
    db.execute("DELETE FROM voice_bookmark_turn WHERE principal_id=?", [principal])?;
    db.execute("DELETE FROM ask_history WHERE principal_id=?", [principal])?;
    Ok(())
}

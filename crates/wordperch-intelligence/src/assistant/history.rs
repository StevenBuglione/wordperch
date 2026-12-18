//! Clearing what a reader asked (Kotlin `Library.clearAskHistory`), in one transaction once they're still signed in.

use rusqlite::Connection;
use wordperch_accounts::Result;

/// The rows `clearAskHistory` deletes: the reader's finished model work, their voice bookmark turns and their Ask
/// history. The unfinished work of the study tickets dropped from memory goes first ([`forget_operations`]): Rust's
/// own, and Kotlin's, which the caller asks Kotlin to drop (hook `study`); a run Kotlin started keeps its row until it
/// settles.
pub fn clear_history(db: &Connection, principal: &str) -> Result<()> {
    db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND finished_at IS NOT NULL",
        [principal],
    )?;
    db.execute("DELETE FROM voice_bookmark_turn WHERE principal_id=?", [principal])?;
    db.execute("DELETE FROM ask_history WHERE principal_id=?", [principal])?;
    Ok(())
}

/// The unfinished model work of the study tickets just dropped from memory (`clearAskHistory`'s first statement).
pub fn forget_operations(db: &Connection, principal: &str, operations: &[String]) -> Result<()> {
    for operation in operations {
        db.execute(
            "DELETE FROM ai_operation WHERE principal_id=? AND id=?",
            [principal, operation.as_str()],
        )?;
    }
    Ok(())
}

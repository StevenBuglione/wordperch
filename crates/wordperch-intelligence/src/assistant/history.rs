use rusqlite::Connection;
use wordperch_accounts::Result;

pub fn clear_history(db: &Connection, principal: &str) -> Result<()> {
    db.execute(
        "DELETE FROM ai_operation WHERE principal_id=? AND finished_at IS NOT NULL",
        [principal],
    )?;
    db.execute("DELETE FROM voice_bookmark_turn WHERE principal_id=?", [principal])?;
    db.execute("DELETE FROM ask_history WHERE principal_id=?", [principal])?;
    Ok(())
}

pub fn forget_operations(db: &Connection, principal: &str, operations: &[String]) -> Result<()> {
    for operation in operations {
        db.execute(
            "DELETE FROM ai_operation WHERE principal_id=? AND id=?",
            [principal, operation.as_str()],
        )?;
    }
    Ok(())
}

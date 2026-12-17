//! A reader's bookmarks once they are made (Kotlin `ReaderBookmarkStore.delete`). Adding one stays in Kotlin: it may
//! prepare the book first.

use rusqlite::Connection;
use wordperch_accounts::{Error, Result};

/// Removes one of the reader's bookmarks.
pub fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
    let gone = db.execute(
        "DELETE FROM reader_bookmark WHERE id=? AND principal_id=?",
        [id, principal],
    )?;
    if gone == 0 {
        return Err(Error::Failure("bookmark_not_found"));
    }
    Ok(())
}

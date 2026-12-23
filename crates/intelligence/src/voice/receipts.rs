use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_intelligence_api::voice::Receipt;
use wordperch_library_api::bookmarks::Bookmarks as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_store::{Error, Result};

use super::commands::Kept;

pub const UNDO_SECONDS: i64 = 60 * 60;
const KEPT_SECONDS: i64 = 24 * 60 * 60;

const NOTE: &str = "note";
const BOOKMARK: &str = "bookmark";

impl Kept {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Note => NOTE,
            Self::Bookmark => BOOKMARK,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Saving<'a> {
    pub id: &'a str,
    pub reader: &'a str,
    pub book: &'a str,
    pub kind: Kept,
    pub target: &'a str,
    pub made: bool,
}

struct Stored {
    receipt: Receipt,
    made: bool,
    undo_until: i64,
}

pub fn record(db: &Connection, saving: &Saving<'_>, now: i64) -> Result<()> {
    db.execute("DELETE FROM voice_action WHERE saved_at<=?", [now - KEPT_SECONDS])?;
    db.execute(
        "INSERT INTO voice_action(id,principal_id,book_id,kind,target_id,made,saved_at,undo_until) VALUES(?,?,?,?,?,?,?,?)
         ON CONFLICT(id) DO NOTHING",
        params![
            saving.id,
            saving.reader,
            saving.book,
            saving.kind.name(),
            saving.target,
            saving.made,
            now,
            now + UNDO_SECONDS
        ],
    )?;
    Ok(())
}

fn stored(db: &Connection, reader: &str, id: &str, now: i64) -> Result<Stored> {
    db.query_row(
        "SELECT kind,target_id,made,undone_at IS NOT NULL,undo_until FROM voice_action WHERE id=? AND principal_id=?",
        [id, reader],
        |r| {
            let (made, undone, undo_until): (bool, bool, i64) = (r.get(2)?, r.get(3)?, r.get(4)?);
            Ok(Stored {
                receipt: Receipt {
                    id: id.to_owned(),
                    kind: r.get(0)?,
                    target: r.get(1)?,
                    undone,
                    undoable: made && !undone && now < undo_until,
                },
                made,
                undo_until,
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("voice_action_not_found"))
}

pub fn find(db: &Connection, reader: &str, id: &str, now: i64) -> Result<Receipt> {
    stored(db, reader, id, now).map(|stored| stored.receipt)
}

pub fn undo<C: crate::Config>(db: &Connection, reader: &str, id: &str, now: i64) -> Result<Receipt> {
    let Stored {
        mut receipt,
        made,
        undo_until,
    } = stored(db, reader, id, now)?;
    if receipt.undone {
        return Ok(receipt);
    }
    if !made {
        return Err(Error::Failure("voice_action_changed"));
    }
    if now >= undo_until {
        return Err(Error::Failure("voice_action_expired"));
    }
    if receipt.kind == NOTE {
        let (note, _) = C::Notes::one(db, reader, &receipt.target)?.ok_or(Error::Failure("voice_action_changed"))?;
        if note.revision != 1 || note.updated_at != note.created_at {
            return Err(Error::Failure("voice_action_changed"));
        }
        C::Notes::delete(db, reader, &receipt.target)?;
    } else {
        match C::Bookmarks::delete(db, reader, &receipt.target) {
            Err(Error::Failure("bookmark_not_found")) => return Err(Error::Failure("voice_action_changed")),
            deleted => deleted?,
        }
    }
    db.execute(
        "UPDATE voice_action SET undone_at=? WHERE id=? AND principal_id=?",
        params![now, id, reader],
    )?;
    receipt.undone = true;
    receipt.undoable = false;
    Ok(receipt)
}

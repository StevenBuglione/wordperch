use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_speech_api::{KEPT, LISTED, PAUSE, Payer, Receipt, Receipts, Sent};
use wordperch_store::{Error, Result, Sqlite};

use crate::Speech;

const fn stored(payer: Payer) -> &'static str {
    match payer {
        Payer::Nobody => "nobody",
        Payer::Owner => "owner",
        Payer::Reader => "reader",
    }
}

fn payer(stored: &str) -> Result<Payer> {
    match stored {
        "nobody" => Ok(Payer::Nobody),
        "owner" => Ok(Payer::Owner),
        "reader" => Ok(Payer::Reader),
        _ => Err(Error::Internal("who pays for a stored reading")),
    }
}

fn record(db: &Connection, sent: &Sent<'_>, now: i64) -> Result<()> {
    let paid_by = stored(sent.payer);
    let going: Option<String> = db
        .query_row(
            "SELECT id FROM speech_receipt
             WHERE principal_id=? AND last_at>=? AND book_id=? AND speaker=? AND destination=? AND paid_by=?
             ORDER BY last_at DESC,rowid DESC LIMIT 1",
            params![
                sent.reader,
                now - PAUSE,
                sent.book,
                sent.speaker,
                sent.destination,
                paid_by
            ],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = going {
        db.execute(
            "UPDATE speech_receipt SET passages=passages+1,characters=characters+?,last_at=MAX(last_at,?),name=?
             WHERE principal_id=? AND id=?",
            params![sent.characters, now, sent.name, sent.reader, id],
        )?;
        return Ok(());
    }
    db.execute(
        "INSERT INTO speech_receipt(principal_id,id,book_id,speaker,name,destination,paid_by,passages,characters,started_at,last_at)
         VALUES(?,?,?,?,?,?,?,1,?,?,?)",
        params![
            sent.reader,
            wordperch_store::uuid()?,
            sent.book,
            sent.speaker,
            sent.name,
            sent.destination,
            paid_by,
            sent.characters,
            now,
            now
        ],
    )?;
    Ok(())
}

fn recent(db: &Connection, reader: &str, now: i64) -> Result<Vec<Receipt>> {
    let mut statement = db.prepare_cached(
        "SELECT id,book_id,name,destination,paid_by,passages,characters,started_at,last_at FROM speech_receipt
         WHERE principal_id=? AND last_at>=? ORDER BY last_at DESC,rowid DESC LIMIT ?",
    )?;
    let mut rows = statement.query(params![reader, now - KEPT, i64::try_from(LISTED).unwrap_or(i64::MAX)])?;
    let mut receipts = Vec::new();
    while let Some(row) = rows.next()? {
        receipts.push(Receipt {
            id: row.get(0)?,
            book: row.get(1)?,
            name: row.get(2)?,
            destination: row.get(3)?,
            payer: payer(&row.get::<_, String>(4)?)?,
            passages: row.get(5)?,
            characters: row.get(6)?,
            started_at: row.get(7)?,
            last_at: row.get(8)?,
        });
    }
    Ok(receipts)
}

fn clear(db: &Connection, reader: &str) -> Result<()> {
    db.execute("DELETE FROM speech_receipt WHERE principal_id=?", [reader])?;
    Ok(())
}

fn expire(db: &Connection, now: i64) -> Result<()> {
    db.execute("DELETE FROM speech_receipt WHERE last_at<?", [now - KEPT])?;
    Ok(())
}

impl Receipts<Sqlite> for Speech {
    #[inline]
    fn record(db: &Connection, sent: &Sent<'_>, now: i64) -> Result<()> {
        record(db, sent, now)
    }

    #[inline]
    fn recent(db: &Connection, reader: &str, now: i64) -> Result<Vec<Receipt>> {
        recent(db, reader, now)
    }

    #[inline]
    fn clear(db: &Connection, reader: &str) -> Result<()> {
        clear(db, reader)
    }

    #[inline]
    fn expire(db: &Connection, now: i64) -> Result<()> {
        expire(db, now)
    }
}

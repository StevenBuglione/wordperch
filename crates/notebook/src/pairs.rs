use rusqlite::{Row, params};
use wordperch_contract::types::{NotePair, NotePairSide, NoteSource};
use wordperch_notebook_api::{Packet, Pair, Place, Ports, Side};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite, uuid};

use crate::fence::Fence;
use crate::model::{Page, blocks, json, kept_page, live_page, written};
use crate::tidy::ahead::Ahead;
use crate::tidy::told_so_far;

mod kept;
mod related;

pub(crate) use kept::{Kept, export, restore};
pub(crate) use related::related;

const SHOWN: usize = 20;
const PAIR: &str = "id, page_id, block_id, book_id, source, quote, other_page_id, other_block_id, other_book_id,
    other_source, other_quote, why, places, created_at, removed_at";

struct Held {
    id: String,
    pair: Pair,
    created_at: i64,
    removed_at: Option<i64>,
}

fn side(r: &Row<'_>, from: usize) -> rusqlite::Result<Side> {
    Ok(Side {
        page: r.get(from)?,
        block: r.get(from + 1)?,
        book: r.get(from + 2)?,
        source: json::<Option<NoteSource>>(r, from + 3)?.ok_or(rusqlite::Error::InvalidQuery)?,
        quote: r.get(from + 4)?,
    })
}

fn held(r: &Row<'_>) -> rusqlite::Result<Held> {
    Ok(Held {
        id: r.get(0)?,
        pair: Pair {
            here: side(r, 1)?,
            there: side(r, 6)?,
            why: r.get(11)?,
            places: json(r, 12)?,
        },
        created_at: r.get(13)?,
        removed_at: r.get(14)?,
    })
}

fn save(db: &Connection, reader: &str, held: &Held) -> Result<()> {
    let Pair {
        here,
        there,
        why,
        places,
    } = &held.pair;
    db.prepare_cached(&format!(
        "INSERT INTO notebook_pair(principal_id, {PAIR}) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
    ))?
    .execute(params![
        reader,
        held.id,
        here.page,
        here.block,
        here.book,
        written(&here.source)?,
        here.quote,
        there.page,
        there.block,
        there.book,
        written(&there.source)?,
        there.quote,
        why,
        written(places)?,
        held.created_at,
        held.removed_at,
    ])?;
    Ok(())
}

fn overlap(a: &NoteSource, b: &NoteSource) -> bool {
    let (Some(a_start), Some(a_end), Some(b_start), Some(b_end)) = (a.start, a.end, b.start, b.end) else {
        return false;
    };
    a.edition == b.edition && a.href == b.href && a_start < b_end && b_start < a_end
}

fn same(a: &Pair, b: &Pair) -> bool {
    let sides = [(&b.here, &b.there), (&b.there, &b.here)];
    sides.into_iter().any(|(one, other)| {
        let pages = a.here.page == one.page && a.there.page == other.page;
        let passages = overlap(&a.here.source, &one.source) && overlap(&a.there.source, &other.source);
        pages || passages
    })
}

fn between(db: &Connection, reader: &str, pair: &Pair) -> Result<Vec<Held>> {
    let mut found = db.prepare_cached(&format!(
        "SELECT {PAIR} FROM notebook_pair WHERE principal_id=?1
            AND (book_id=?2 AND other_book_id=?3 OR book_id=?3 AND other_book_id=?2)"
    ))?;
    let found = found.query_map([reader, &pair.here.book, &pair.there.book], held)?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

fn known(db: &Connection, reader: &str, pair: &Pair) -> Result<bool> {
    Ok(between(db, reader, pair)?.iter().any(|held| same(&held.pair, pair)))
}

fn tells_ahead<P: Ports<Sqlite>>(db: &Connection, reader: &str, packet: &Packet, pair: &Pair) -> Result<bool> {
    let reading = P::reading(db, reader, &pair.there.book, &[])?;
    let read = reading.read.iter().map(|passage| passage.text.as_str());
    let lines = packet.elsewhere.iter().filter(|line| line.side == pair.there);
    let lines = lines.flat_map(|line| [line.title.as_str(), line.text.as_str(), line.side.quote.as_str()]);
    let known = read.chain(lines).chain(told_so_far(packet));
    Ok(Ahead::new(&reading.unread, known).told(&pair.why))
}

struct Lines<'a> {
    db: &'a Connection,
    reader: &'a str,
    fence: Fence<'a>,
}

impl<'a> Lines<'a> {
    fn new(db: &'a Connection, reader: &'a str) -> Self {
        Self {
            db,
            reader,
            fence: Fence::new(db, reader),
        }
    }

    fn page<P: Ports<Sqlite>>(&mut self, side: &Side) -> Result<Option<Page>> {
        let page = kept_page(self.db, self.reader, &side.page)?;
        let Some(page) = page.filter(|page| page.deleted_at.is_none()) else {
            return Ok(None);
        };
        let block = blocks(self.db, &page.id)?
            .into_iter()
            .find(|block| block.id == side.block);
        match block {
            Some(block) if self.fence.shown::<P>(&block)? => Ok(Some(page)),
            _ => Ok(None),
        }
    }

    fn open<P: Ports<Sqlite>>(&mut self, pair: &Pair) -> Result<bool> {
        for book in [&pair.here.book, &pair.there.book] {
            if self.fence.private::<P>(book)? {
                return Ok(false);
            }
        }
        Ok(self.fence.open::<P>(&pair.places)?
            && self.page::<P>(&pair.here)?.is_some()
            && self.page::<P>(&pair.there)?.is_some())
    }
}

pub(crate) fn keep<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    packet: &Packet,
    pairs: &[Pair],
    now: i64,
) -> Result<()> {
    let mut lines = Lines::new(db, reader);
    for pair in pairs {
        if known(db, reader, pair)? || !lines.open::<P>(pair)? || tells_ahead::<P>(db, reader, packet, pair)? {
            continue;
        }
        let held = Held {
            id: uuid()?,
            pair: pair.clone(),
            created_at: now,
            removed_at: None,
        };
        save(db, reader, &held)?;
    }
    Ok(())
}

fn wire<P: Ports<Sqlite>>(db: &Connection, side: Side) -> Result<NotePairSide> {
    Ok(NotePairSide {
        book_title: P::title(db, &side.book)?,
        page: side.page,
        block: side.block,
        book: side.book,
        quote: side.quote,
        chapter: side.source.chapter,
    })
}

pub(crate) fn pairs<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &str) -> Result<Vec<NotePair>> {
    live_page(db, reader, page)?;
    let mut found = db.prepare_cached(&format!(
        "SELECT {PAIR} FROM notebook_pair WHERE principal_id=?1 AND removed_at IS NULL
            AND (page_id=?2 OR other_page_id=?2) ORDER BY created_at DESC, id"
    ))?;
    let mut found = found.query_map([reader, page], held)?;
    let (mut shown, mut lines) = (Vec::new(), Lines::new(db, reader));
    while shown.len() < SHOWN
        && let Some(held) = found.next().transpose()?
    {
        if !lines.open::<P>(&held.pair)? {
            continue;
        }
        let Pair { here, there, why, .. } = held.pair;
        let (here, there) = if here.page == page {
            (here, there)
        } else {
            (there, here)
        };
        shown.push(NotePair {
            id: held.id,
            why,
            here: wire::<P>(db, here)?,
            there: wire::<P>(db, there)?,
        });
    }
    Ok(shown)
}

pub(crate) fn remove(db: &Connection, reader: &str, id: &str, now: i64) -> Result<Vec<String>> {
    let mut found = db.prepare_cached(&format!(
        "SELECT {PAIR} FROM notebook_pair WHERE id=? AND principal_id=?"
    ))?;
    let found = found.query_map([id, reader], held)?.next().transpose()?;
    let pair = found.ok_or(Error::Failure("notebook_page_not_found"))?.pair;
    db.prepare_cached(
        "UPDATE notebook_pair SET removed_at=?, why='', quote='', other_quote='' WHERE id=? AND removed_at IS NULL",
    )?
    .execute(params![now, id])?;
    Ok(vec![pair.here.page, pair.there.page])
}

pub(crate) fn forget(db: &Connection, reader: &str, book: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_pair WHERE principal_id=?1 AND (book_id=?2 OR other_book_id=?2)")?
        .execute([reader, book])?;
    Ok(())
}

fn owner(db: &Connection, id: &str) -> Result<bool> {
    Ok(
        db.query_row_cached("SELECT EXISTS (SELECT 1 FROM notebook_pair WHERE id=?)", [id], |r| {
            r.get(0)
        })?,
    )
}

fn books_of(places: &[Place]) -> impl Iterator<Item = &str> {
    places.iter().map(|place| place.book.as_str())
}

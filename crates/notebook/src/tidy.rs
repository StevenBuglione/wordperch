use serde_json::Value;
use wordperch_notebook_api::{KnownBlock, KnownPage, Outcome, Packet, Ports, Tidied, Tidying};
use wordperch_store::{Connection, Error, Result, Sqlite};

use crate::record::Weighed;
use crate::{apply, pairs, quiet, record, way};

mod across;
pub(crate) mod ahead;
mod answer;
mod ask;
pub(crate) mod draft;
mod facts;
mod gather;
mod judge;
pub(crate) mod quotes;
mod said;
mod wonder;

pub(crate) use answer::{About, number};
pub(crate) use ask::{THEIR_RULES, asking, excerpt, list, numbered, object, scrap as scrap_line, theirs};
pub(crate) use facts::Facts;
pub(crate) use gather::{Held, known, new_scraps, operation, packet, pages as held_pages, spread_passages};
pub(crate) use judge::{known as told_so_far, scrap_source};
pub(crate) use said::{LONGEST_NOTE, line, one_idea, question, quoted, title};

pub(crate) const WORDPERCH: &str = "wordperch";
pub(crate) const FROM: &str = "from";
pub(crate) const ANSWERS: &str = "answers";
const MOVED_BACK: &str = "notebook_reader_moved_back";
const CHANGED: &str = "notebook_changed";

pub(crate) fn may_be_replaced(block: &KnownBlock) -> bool {
    !block.by_reader && block.kind == "paragraph"
}

fn replaceable(packet: &Packet) -> impl Iterator<Item = (&KnownPage, &KnownBlock)> {
    let blocks = packet
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter().map(move |block| (page, block)));
    blocks.filter(|(_, block)| may_be_replaced(block))
}

pub(crate) fn judged(packet: &Packet, answer: &Value) -> std::result::Result<Option<Tidying>, &'static str> {
    judge::judged(packet, answer)
}

pub(crate) fn tidy<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    packet: &Packet,
    tidying: &Tidying,
    now: i64,
) -> Result<Tidied> {
    match applied::<P>(db, reader, packet, tidying, now) {
        Err(Error::Failure(code)) => Ok(Tidied::Refused(code)),
        other => other,
    }
}

fn applied<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    packet: &Packet,
    tidying: &Tidying,
    now: i64,
) -> Result<Tidied> {
    if P::private(db, reader, &packet.book)? {
        return Err(Error::Failure("intelligence_book_private"));
    }
    if record::asked_before(db, reader, &packet.operation)?.is_some() {
        return Err(Error::Failure("operation_reused"));
    }
    let reached = P::here(db, reader, &packet.book)?
        .is_some_and(|here| here.edition == packet.place.edition && here.spot() >= packet.place.spot());
    if !reached {
        return Ok(Tidied::Refused(MOVED_BACK));
    }
    let considered = record::considered(db, reader, 0)?;
    if packet.scraps.iter().any(|scrap| considered.contains(&scrap.id)) {
        return Ok(Tidied::Refused(CHANGED));
    }
    let weighed = Weighed {
        considered: &tidying.considered,
        asked: tidying.asked,
        about: Some(&tidying.about),
        book: Some(&packet.book),
        helped: false,
    };
    Ok(match apply::weighed::<P>(db, reader, &tidying.edits, weighed, now)? {
        Outcome::Applied(applied) => {
            for (older, newer) in &tidying.clashes {
                way::set_aside(db, reader, older, newer)?;
            }
            quiet::keep(db, reader, packet, &tidying.wonders, now)?;
            pairs::keep::<P>(db, reader, packet, &tidying.pairs, now)?;
            Tidied::Applied(applied)
        }
        Outcome::Conflict(_) => Tidied::Refused(CHANGED),
    })
}

use rusqlite::{Connection, Result};
use wordperch_sources_api::books::{Book, Fetched, Said};
use wordperch_sources_api::records::Identifier;

use super::judging::{self, Picked};
use super::{Held, Kept, Outcome, ask_the_others, held, keep};

pub(super) fn advised(
    db: &Connection,
    book: Book<'_>,
    said: &Said,
    number: &Identifier,
    fetched: Vec<Fetched>,
    now: i64,
) -> Result<bool> {
    if held(db, book)?.iter().any(|row| Held::about_it(row).is_some()) {
        return Ok(false);
    }
    let (mut sure, mut doubtful) = (Vec::new(), Vec::new());
    for one in fetched {
        match judging::advised(said, number, one.records) {
            Picked::One(record) => sure.push((one.source, one.version, vec![*record])),
            Picked::Several(records) => doubtful.push((one.source, one.version, records)),
            Picked::Nothing => {}
        }
    }
    let certain = !sure.is_empty();
    let (outcome, taken) = if certain {
        (Outcome::Found, sure)
    } else {
        (Outcome::Unsure, doubtful)
    };
    for (source, version, records) in &taken {
        let kept = Kept {
            source,
            version,
            outcome,
            records,
            chosen: false,
            tried: false,
            again_at: now + outcome.again(),
        };
        keep(db, book, &kept, now)?;
    }
    if certain {
        ask_the_others(db, book, now)?;
    }
    Ok(!taken.is_empty())
}

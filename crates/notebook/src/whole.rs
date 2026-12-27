use serde_json::Value;
use wordperch_notebook_api::{Outcome, Ports, Tidied, Tidying, Whole};
use wordperch_store::{Connection, Error, Result, Sqlite};

use crate::record::Weighed;
use crate::{apply, record};

mod answer;
mod ask;
mod gather;
mod judge;

pub(crate) use ask::asking;
pub(crate) use gather::whole;

pub(crate) const PART: &str = "part";
pub(crate) const PAGES: &str = "pages";
pub(crate) const BOOK: &str = "book";
pub(crate) const MEETS: &str = "meets";
const MOVED_BACK: &str = "notebook_reader_moved_back";
const CHANGED: &str = "notebook_changed";

pub(crate) fn judged(whole: &Whole, answer: &Value) -> std::result::Result<Option<Tidying>, &'static str> {
    judge::judged(whole, answer)
}

pub(crate) fn save<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    whole: &Whole,
    written: &Tidying,
    now: i64,
) -> Result<Tidied> {
    match applied::<P>(db, reader, whole, written, now) {
        Err(Error::Failure(code)) => Ok(Tidied::Refused(code)),
        other => other,
    }
}

fn applied<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    whole: &Whole,
    written: &Tidying,
    now: i64,
) -> Result<Tidied> {
    if P::private(db, reader, &whole.book)? {
        return Err(Error::Failure("intelligence_book_private"));
    }
    if record::asked_before(db, reader, &whole.operation)?.is_some() {
        return Err(Error::Failure("operation_reused"));
    }
    let reached = P::here(db, reader, &whole.book)?
        .is_some_and(|here| here.edition == whole.place.edition && here.spot() >= whole.place.spot());
    if !reached {
        return Ok(Tidied::Refused(MOVED_BACK));
    }
    let made_since = whole.page.is_none() && gather::page_of::<P>(db, reader, &whole.book)?.is_some();
    if made_since {
        return Ok(Tidied::Refused(CHANGED));
    }
    let weighed = Weighed {
        considered: &[],
        asked: false,
        about: Some(&written.about),
        book: Some(&whole.book),
        helped: false,
    };
    Ok(match apply::weighed::<P>(db, reader, &written.edits, weighed, now)? {
        Outcome::Applied(applied) => Tidied::Applied(applied),
        Outcome::Conflict(_) => Tidied::Refused(CHANGED),
    })
}

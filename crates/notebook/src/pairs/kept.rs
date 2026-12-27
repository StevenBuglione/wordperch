use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use wordperch_contract::types::NoteSource;
use wordperch_core::utf16;
use wordperch_notebook_api::{Pair, Place, Side};
use wordperch_store::{Connection, Error, Result, uuid};

use super::{Held, PAIR, books_of, held, known, owner, save};
use crate::model::{blocks, live_page};

const INVALID: Error = Error::Failure("invalid_archive");
const LONGEST: usize = 4_000;
const MOST: usize = 5_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Kept {
    id: String,
    here: KeptSide,
    there: KeptSide,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    why: String,
    places: Vec<Place>,
    created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    removed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeptSide {
    page: String,
    block: String,
    book: String,
    source: NoteSource,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    quote: String,
}

impl From<Side> for KeptSide {
    fn from(side: Side) -> Self {
        Self {
            page: side.page,
            block: side.block,
            book: side.book,
            source: side.source,
            quote: side.quote,
        }
    }
}

impl From<&KeptSide> for Side {
    fn from(kept: &KeptSide) -> Self {
        Self {
            page: kept.page.clone(),
            block: kept.block.clone(),
            book: kept.book.clone(),
            source: kept.source.clone(),
            quote: kept.quote.clone(),
        }
    }
}

impl Kept {
    fn is_whole(&self) -> bool {
        let words = [&self.why, &self.here.quote, &self.there.quote];
        let told = words
            .iter()
            .all(|text| utf16::is_blank(text) == self.removed_at.is_some());
        let placed = [&self.here.book, &self.there.book]
            .into_iter()
            .all(|book| books_of(&self.places).any(|held| held == book));
        told && placed
            && words.iter().all(|text| utf16::utf16_len(text) <= LONGEST)
            && self.here.page != self.there.page
            && self.here.book != self.there.book
    }
}

pub(crate) fn export(db: &Connection, reader: &str, pages: &HashSet<&str>) -> Result<Vec<Kept>> {
    let mut found = db.prepare_cached(&format!(
        "SELECT {PAIR} FROM notebook_pair WHERE principal_id=? ORDER BY created_at, id"
    ))?;
    let found: Vec<Held> = found.query_map([reader], held)?.collect::<rusqlite::Result<_>>()?;
    let here = |held: &Held| {
        [&held.pair.here, &held.pair.there]
            .iter()
            .all(|side| pages.contains(side.page.as_str()))
    };
    let kept = found.into_iter().filter(here).map(|held| Kept {
        id: held.id,
        here: held.pair.here.into(),
        there: held.pair.there.into(),
        why: held.pair.why,
        places: held.pair.places,
        created_at: held.created_at,
        removed_at: held.removed_at,
    });
    Ok(kept.collect())
}

pub(crate) fn restore(db: &Connection, reader: &str, pairs: &[Kept]) -> Result<()> {
    if pairs.len() > MOST || !pairs.iter().all(Kept::is_whole) {
        return Err(INVALID);
    }
    for kept in pairs {
        let pair = Pair {
            here: (&kept.here).into(),
            there: (&kept.there).into(),
            why: kept.why.clone(),
            places: kept.places.clone(),
        };
        let mut lines_are_here = true;
        for side in [&pair.here, &pair.there] {
            let page = live_page(db, reader, &side.page).ok();
            let of_its_book = page.is_some_and(|page| page.book.as_ref() == Some(&side.book));
            let gone = kept.removed_at.is_none() && !blocks(db, &side.page)?.iter().any(|block| block.id == side.block);
            lines_are_here &= of_its_book && !gone;
        }
        if !lines_are_here || known(db, reader, &pair)? {
            continue;
        }
        let id = if owner(db, &kept.id)? { uuid()? } else { kept.id.clone() };
        let held = Held {
            id,
            pair,
            created_at: kept.created_at,
            removed_at: kept.removed_at,
        };
        save(db, reader, &held)?;
    }
    Ok(())
}

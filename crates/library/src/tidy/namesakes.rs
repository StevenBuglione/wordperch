use std::collections::{BTreeMap, BTreeSet, HashSet};

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_core::names::fold;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::tidy::{About, Certainty, Namesakes, Place, Reason, Recorded, Side};
use wordperch_store::Result;

use super::authors::{Records, Shelved, shelved, well_written};
use super::decisions::Decided;
use super::{are_apart, suggestion};
use crate::fitting::NATIVE;

pub(super) fn letters(name: &str) -> String {
    fold(name).split(' ').collect()
}

pub(super) fn shown_to(db: &Connection, library: &Place, readers: Vec<String>) -> Result<Option<Vec<String>>> {
    if library.connection == NATIVE {
        return Ok(Some(readers));
    }
    let mut found = Vec::new();
    let mut asked = db.prepare_cached(
        "SELECT EXISTS(SELECT 1 FROM json_each(libraries) l WHERE l.value=?3) FROM catalog_sync
         WHERE principal_id=?1 AND connection_id=?2 AND finished_at IS NOT NULL AND libraries IS NOT NULL
            AND age_rating IS NULL",
    )?;
    for reader in readers {
        let shown = asked
            .query_row([&reader, &library.connection, &library.id], |r| r.get(0))
            .optional()?;
        match shown {
            Some(true) => found.push(reader),
            Some(false) => {}
            None => return Ok(None),
        }
    }
    Ok(Some(found))
}

fn folders(db: &Connection) -> rusqlite::Result<HashSet<String>> {
    db.prepare_cached("SELECT connection_id FROM library_member WHERE provider IN ('managed','folder')")?
        .query_map([], |r| r.get(0))?
        .collect()
}

pub(super) fn pairs<'a>(authors: &'a [Shelved], folders: &HashSet<String>) -> Vec<[&'a Shelved; 2]> {
    let mut named: BTreeMap<String, Vec<&Shelved>> = BTreeMap::new();
    for author in authors {
        named.entry(letters(&author.side.name)).or_default().push(author);
    }
    named
        .into_iter()
        .filter(|(letters, _)| !letters.is_empty())
        .filter_map(|(_, authors)| <[&Shelved; 2]>::try_from(authors).ok())
        .filter(|authors| {
            authors
                .iter()
                .flat_map(|author| &author.libraries)
                .any(|library| library.connection == NATIVE && folders.contains(&library.id))
        })
        .collect()
}

pub(super) fn find(db: &Connection, view: &View, recorded: &[Recorded]) -> Result<Vec<Namesakes>> {
    let folders = folders(db)?;
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let authors = shelved(db, view)?;
    let apart = Decided::read(db)?.apart(About::Author);
    let records = Records::new(recorded);
    let stays = |side: &Side| {
        let elsewhere = side.place.connection != NATIVE;
        (elsewhere, usize::from(well_written(&side.name)))
    };
    Ok(pairs(&authors, &folders)
        .into_iter()
        .filter(|[a, b]| {
            let (a, b) = (&a.side.place, &b.side.place);
            !are_apart(&apart, a, b) && !records.compare(a, b).1
        })
        .map(|[a, b]| Namesakes {
            suggestion: suggestion(
                About::Author,
                Certainty::Spelling,
                vec![a.side.clone(), b.side.clone()],
                stays,
                vec![Reason::Spelling],
            ),
            libraries: a.libraries.union(&b.libraries).cloned().collect(),
        })
        .collect())
}

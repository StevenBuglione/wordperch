use rusqlite::params;
use serde::{Deserialize, Serialize};
use wordperch_contract::types::NoteAuthor;
use wordperch_notebook_api::{LAYOUTS, PLAIN};
use wordperch_store::{Connection, Error, Result, uuid};

use super::{RULES, clashes, layout, next, owner, rules, sentence};
use crate::check;
use crate::model::{author, author_of};

const INVALID: Error = Error::Failure("invalid_archive");

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Kept {
    #[serde(skip_serializing_if = "Option::is_none")]
    layout: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    rules: Vec<KeptRule>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    set_aside: Vec<(String, String)>,
}

#[derive(Debug, Serialize, Deserialize)]
struct KeptRule {
    id: String,
    words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    book: Option<String>,
    author: NoteAuthor,
}

impl Kept {
    pub(crate) const fn is_empty(&self) -> bool {
        self.layout.is_none() && self.rules.is_empty()
    }
}

pub(crate) fn export(db: &Connection, reader: &str, only: Option<&[String]>) -> Result<Kept> {
    let mut held = rules(db, reader)?;
    if let Some(books) = only {
        held.retain(|rule| rule.book.as_ref().is_some_and(|book| books.contains(book)));
    }
    let here = |id: &str| held.iter().any(|rule| rule.id == id);
    let clashes = clashes(db, reader)?.into_iter();
    let set_aside = clashes
        .filter(|clash| here(&clash.older) && here(&clash.newer))
        .map(|clash| (clash.older, clash.newer))
        .collect();
    let layout = Some(layout(db, reader)?).filter(|layout| only.is_none() && layout != PLAIN);
    let kept = held.into_iter().map(|rule| KeptRule {
        author: author_of(&rule.by),
        id: rule.id,
        words: rule.words,
        book: rule.book,
    });
    Ok(Kept {
        layout,
        rules: kept.collect(),
        set_aside,
    })
}

pub(crate) fn restore(db: &Connection, reader: &str, kept: &Kept, now: i64) -> Result<()> {
    if let Some(chosen) = &kept.layout {
        if !LAYOUTS.contains(&chosen.as_str()) {
            return Err(INVALID);
        }
        if layout(db, reader)? == PLAIN {
            super::choose(db, reader, chosen, now)?;
        }
    }
    let mut ids: Vec<(String, String)> = Vec::new();
    for rule in &kept.rules {
        check::page_id(Some(&rule.id)).map_err(|_| INVALID)?;
        let words = sentence(&rule.words).map_err(|_| INVALID)?;
        let held = rules(db, reader)?;
        let same = held
            .iter()
            .find(|known| known.id == rule.id || known.words == words && known.book == rule.book);
        if let Some(known) = same {
            ids.push((rule.id.clone(), known.id.clone()));
            continue;
        }
        if i64::try_from(held.len()).unwrap_or(i64::MAX) >= RULES {
            return Err(Error::Failure("notebook_rules_full"));
        }
        let taken = owner(db, &rule.id)?.is_some();
        let id = if taken { uuid()? } else { rule.id.clone() };
        db.prepare_cached(
            "INSERT INTO notebook_rule(id, principal_id, book_id, words, author, sort, created_at, updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",
        )?
        .execute(params![
            id,
            reader,
            rule.book,
            words,
            author(rule.author),
            next(db, reader)?,
            now
        ])?;
        ids.push((rule.id.clone(), id));
    }
    let now_called = |id: &str| ids.iter().find(|(was, _)| was == id).map(|(_, now)| now.as_str());
    for (older, newer) in &kept.set_aside {
        if let (Some(older), Some(newer)) = (now_called(older), now_called(newer)) {
            super::set_aside(db, reader, older, newer)?;
        }
    }
    Ok(())
}

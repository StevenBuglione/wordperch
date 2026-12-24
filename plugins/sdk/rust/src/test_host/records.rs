use std::collections::BTreeMap;

use super::imports::granted;
use super::{State, current};
use crate::manifest::STORAGE;
use crate::records::{Change, Entry, LONGEST_PAGE, MOST_CHANGES, MOST_IDS, Position};
use crate::text::length;

const MOST_WORDS: usize = 8;

pub(super) type Lists = BTreeMap<String, BTreeMap<String, Entry>>;

fn check(change: &Change) -> Result<(), String> {
    let (list, id) = match change {
        Change::Put((list, entry)) => {
            for (field, text, most) in [
                ("order", &entry.order, 4_000),
                ("words", &entry.words, 2_000),
                ("value", &entry.value, 16_000),
            ] {
                if length(text) > most {
                    return Err(format!("An entry's {field} is limited to {most} characters."));
                }
            }
            (list, Some(&entry.id))
        }
        Change::Delete((list, id)) => (list, Some(id)),
        Change::Clear((list, _)) => (list, None),
    };
    let named = |text: &String| (1..=200).contains(&length(text));
    if named(list) && id.is_none_or(named) {
        Ok(())
    } else {
        Err("Names and ids are 1 to 200 characters.".into())
    }
}

pub(crate) fn write(changes: &[Change]) -> Result<(), String> {
    current(|state| {
        granted(state, STORAGE, "records");
        if changes.len() > MOST_CHANGES {
            return Err(format!("At most {MOST_CHANGES} changes are made at once."));
        }
        changes.iter().try_for_each(check)?;
        for change in changes {
            match change {
                Change::Put((list, entry)) => {
                    let list = state.records.entry(list.clone()).or_default();
                    list.insert(entry.id.clone(), entry.clone());
                }
                Change::Delete((list, id)) => {
                    state.records.entry(list.clone()).or_default().remove(id);
                }
                Change::Clear((list, prefix)) => {
                    let list = state.records.entry(list.clone()).or_default();
                    list.retain(|_, entry| !entry.order.starts_with(prefix));
                }
            }
        }
        Ok(())
    })
}

pub(super) fn sorted(state: &State, list: &str) -> Vec<Entry> {
    let entries = state.records.get(list).into_iter().flat_map(BTreeMap::values);
    let mut entries: Vec<Entry> = entries.cloned().collect();
    entries.sort_by(|a, b| (&a.order, &a.id).cmp(&(&b.order, &b.id)));
    entries
}

fn limited(entries: impl Iterator<Item = Entry>, limit: u32) -> Vec<Entry> {
    let limit = limit.clamp(1, LONGEST_PAGE);
    entries.take(usize::try_from(limit).unwrap_or(usize::MAX)).collect()
}

pub(crate) fn get(list: &str, ids: &[String]) -> Vec<Entry> {
    current(|state| {
        granted(state, STORAGE, "records");
        let list = state.records.get(list);
        let found = ids.iter().take(MOST_IDS).filter_map(|id| list?.get(id).cloned());
        found.collect()
    })
}

pub(crate) fn page(list: &str, prefix: &str, after: Option<&Position>, limit: u32) -> Vec<Entry> {
    current(|state| {
        granted(state, STORAGE, "records");
        let entries = sorted(state, list).into_iter().filter(|entry| {
            entry.order.starts_with(prefix)
                && after.is_none_or(|after| (&entry.order, &entry.id) > (&after.order, &after.id))
        });
        limited(entries, limit)
    })
}

pub(crate) fn search(list: &str, words: &str, skip: u32, limit: u32) -> Vec<Entry> {
    current(|state| {
        granted(state, STORAGE, "records");
        let words = words.to_lowercase();
        let words: Vec<&str> = words.split_whitespace().take(MOST_WORDS).collect();
        let entries = sorted(state, list)
            .into_iter()
            .filter(|entry| !words.is_empty() && words.iter().all(|word| entry.words.contains(word)));
        limited(entries.skip(usize::try_from(skip).unwrap_or(usize::MAX)), limit)
    })
}

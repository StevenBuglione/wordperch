//! `studyCache`: the drafts a model wrote, kept for the same evidence, edition, reader, model and request (48 at
//! most, the least recently used going first). No account's text is in a key. Only a run on a model fills it: a
//! request answered from the passages alone leaves it as it is.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use wordperch_domain::intelligence::study::StudyDraft;

const SIZE: usize = 48;

#[derive(Debug)]
struct Cached {
    key: String,
    reader: String,
    book: String,
    draft: StudyDraft,
}

/// The process's study drafts.
#[derive(Debug, Default)]
pub struct Cache(Mutex<VecDeque<Cached>>);

impl Cache {
    /// The draft kept under `key`, now the most recently used.
    pub fn get(&self, key: &str) -> Option<StudyDraft> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = entries.iter().position(|c| c.key == key)?;
        let entry = entries.remove(at)?;
        let draft = entry.draft.clone();
        entries.push_back(entry);
        Some(draft)
    }

    /// Keeps `draft` under `key` for `reader`'s `book`.
    pub fn put(&self, key: &str, reader: &str, book: &str, draft: StudyDraft) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|c| c.key != key);
        entries.push_back(Cached {
            key: key.to_owned(),
            reader: reader.to_owned(),
            book: book.to_owned(),
            draft,
        });
        while entries.len() > SIZE {
            entries.pop_front();
        }
    }

    /// Drops `reader`'s drafts, for `book` or all of them.
    pub fn forget(&self, reader: &str, book: Option<&str>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|c| c.reader != reader || book.is_some_and(|b| b != c.book));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_recently_used_goes_first_and_a_reader_is_forgotten() {
        let cache = Cache::default();
        for n in 0..SIZE {
            cache.put(&n.to_string(), "ann", "b1", StudyDraft::default());
        }
        assert!(cache.get("0").is_some());
        cache.put("new", "bob", "b2", StudyDraft::default());
        assert!(cache.get("1").is_none() && cache.get("0").is_some());
        cache.forget("ann", Some("b2"));
        assert!(cache.get("0").is_some());
        cache.forget("ann", None);
        assert!(cache.get("0").is_none() && cache.get("new").is_some());
    }
}

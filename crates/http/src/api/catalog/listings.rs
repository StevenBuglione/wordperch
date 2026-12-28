use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::{Mutex, PoisonError};

use wordperch_library_provider_api::SeriesListing;

#[derive(Debug, Default)]
pub(in crate::api) struct Listings(Mutex<HashMap<String, u64>>);

impl Listings {
    pub(in crate::api) fn moved_on(&self, subject: &str, now: u64) -> Option<bool> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert(subject.to_owned(), now).map(|before| before != now)
    }
}

pub(in crate::api) fn fingerprint(listed: &[SeriesListing]) -> u64 {
    let mut rows: Vec<_> = listed
        .iter()
        .map(|row| (&row.id, &row.section, &row.name, &row.revision, row.pages_read))
        .collect();
    rows.sort_unstable();
    let mut hasher = DefaultHasher::new();
    rows.hash(&mut hasher);
    hasher.finish()
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use wordperch_library_provider_api::LibrarySection;

const PEOPLE_HELD: usize = 16;

#[derive(Debug)]
struct Entry<P> {
    principal: String,
    sections: Vec<LibrarySection>,
    snapshot: P,
    outdated: bool,
}

#[derive(Debug)]
struct Kept<P> {
    round: u64,
    entries: Vec<Entry<P>>,
}

#[derive(Debug)]
pub(in crate::api) struct Cache<P> {
    kept: Mutex<Kept<P>>,
    listing: tokio::sync::Mutex<()>,
    namesakes_due: AtomicBool,
    unfinished: AtomicBool,
}

impl<P> Default for Cache<P> {
    fn default() -> Self {
        Self {
            kept: Mutex::new(Kept {
                round: 0,
                entries: Vec::new(),
            }),
            listing: tokio::sync::Mutex::default(),
            namesakes_due: AtomicBool::new(true),
            unfinished: AtomicBool::new(false),
        }
    }
}

impl<P> Cache<P> {
    pub(in crate::api) fn clear(&self) {
        let mut kept = self.kept();
        kept.round += 1;
        kept.entries.clear();
    }

    pub(super) fn outdate(&self) {
        let mut kept = self.kept();
        kept.round += 1;
        for entry in &mut kept.entries {
            entry.outdated = true;
        }
    }

    pub(super) fn forget_outdated(&self) {
        self.kept().entries.retain(|entry| !entry.outdated);
    }

    pub(super) async fn one_at_a_time(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.listing.lock().await
    }

    pub(super) fn namesakes_due(&self) -> bool {
        self.namesakes_due.load(Ordering::Relaxed)
    }

    pub(super) fn set_namesakes_due(&self, due: bool) {
        self.namesakes_due.store(due, Ordering::Relaxed);
    }

    pub(super) fn unfinished(&self) -> bool {
        self.unfinished.load(Ordering::Relaxed)
    }

    pub(super) fn set_unfinished(&self, unfinished: bool) {
        self.unfinished.store(unfinished, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(super) fn is_listing(&self) -> bool {
        self.listing.try_lock().is_err()
    }

    pub(super) fn round(&self) -> u64 {
        self.kept().round
    }

    pub(super) fn keep(&self, round: u64, principal: &str, sections: &[LibrarySection], snapshot: P) {
        let mut kept = self.kept();
        if kept.round != round {
            return;
        }
        kept.entries.retain(|entry| entry.principal != *principal);
        if kept.entries.len() >= PEOPLE_HELD {
            kept.entries.remove(0);
        }
        kept.entries.push(Entry {
            principal: principal.to_owned(),
            sections: sections.to_vec(),
            snapshot,
            outdated: false,
        });
    }

    fn kept(&self) -> MutexGuard<'_, Kept<P>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<P: Clone> Cache<P> {
    pub(super) fn any(&self, principal: &str, sections: &[LibrarySection]) -> Option<P> {
        self.found(principal, sections, true)
    }

    pub(super) fn current(&self, principal: &str, sections: &[LibrarySection]) -> Option<P> {
        self.found(principal, sections, false)
    }

    fn found(&self, principal: &str, sections: &[LibrarySection], or_outdated: bool) -> Option<P> {
        self.kept()
            .entries
            .iter()
            .find(|entry| {
                entry.principal == *principal && entry.sections == sections && (or_outdated || !entry.outdated)
            })
            .map(|entry| entry.snapshot.clone())
    }
}

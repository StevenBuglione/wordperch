use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use wordperch_library_provider_api::LibrarySection;

const PEOPLE_HELD: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Current,
    Outdated,
    Unstored,
    BooksOnly,
}

#[derive(Debug)]
struct Entry<P> {
    principal: String,
    sections: Vec<LibrarySection>,
    snapshot: P,
    state: State,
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
    rounds_waiting: AtomicU32,
    rounds_begun: AtomicU64,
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
            rounds_waiting: AtomicU32::new(0),
            rounds_begun: AtomicU64::new(0),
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
            if entry.state != State::BooksOnly {
                entry.state = State::Outdated;
            }
        }
    }

    pub(super) fn keep_for_books_only(&self) {
        let mut kept = self.kept();
        kept.round += 1;
        for entry in &mut kept.entries {
            entry.state = State::BooksOnly;
        }
    }

    pub(super) fn forget_outdated(&self) {
        self.kept()
            .entries
            .retain(|entry| matches!(entry.state, State::Current | State::Unstored));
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

    pub(super) fn set_unfinished(&self, unfinished: bool) -> bool {
        self.unfinished.swap(unfinished, Ordering::Relaxed)
    }

    pub(in crate::api) fn round_begins(&self) {
        self.rounds_begun.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn rounds_begun(&self) -> u64 {
        self.rounds_begun.load(Ordering::Relaxed)
    }

    pub(super) fn round_waits(&self) -> u32 {
        self.rounds_waiting.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(super) fn rounds_waiting(&self) -> u32 {
        self.rounds_waiting.load(Ordering::Relaxed)
    }

    pub(super) fn none_waits(&self) {
        self.rounds_waiting.store(0, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(super) fn is_listing(&self) -> bool {
        self.listing.try_lock().is_err()
    }

    pub(super) fn round(&self) -> u64 {
        self.kept().round
    }

    pub(super) fn keep(&self, round: u64, principal: &str, sections: &[LibrarySection], snapshot: P, state: State) {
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
            state,
        });
    }

    fn kept(&self) -> MutexGuard<'_, Kept<P>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<P: Clone> Cache<P> {
    pub(super) fn any(&self, principal: &str, sections: &[LibrarySection]) -> Option<P> {
        self.found(principal, sections, |state| state != State::BooksOnly)
    }

    pub(super) fn current(&self, principal: &str, sections: &[LibrarySection]) -> Option<P> {
        self.found(principal, sections, |state| state == State::Current)
    }

    pub(super) fn for_a_book(&self, principal: &str, sections: &[LibrarySection]) -> Option<P> {
        self.found(principal, sections, |_| true)
    }

    fn found(&self, principal: &str, sections: &[LibrarySection], fits: impl Fn(State) -> bool) -> Option<P> {
        self.kept()
            .entries
            .iter()
            .find(|entry| entry.principal == *principal && entry.sections == sections && fits(entry.state))
            .map(|entry| entry.snapshot.clone())
    }
}

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const MOST: usize = 64;
const KEPT_FREE: usize = 16;
const ALWAYS: usize = 4;

type Held = Arc<Mutex<HashMap<String, usize>>>;

#[derive(Debug)]
pub(super) struct Listeners {
    free: Arc<Semaphore>,
    held: Held,
}

#[derive(Debug)]
pub(super) struct Place {
    reader: String,
    held: Held,
    _permit: OwnedSemaphorePermit,
}

impl Default for Listeners {
    fn default() -> Self {
        Self {
            free: Arc::new(Semaphore::new(MOST)),
            held: Held::default(),
        }
    }
}

fn lock(held: &Held) -> MutexGuard<'_, HashMap<String, usize>> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Listeners {
    pub(super) fn place(&self, reader: &str) -> Option<Place> {
        let mut held = lock(&self.held);
        let own = held.get(reader).copied().unwrap_or(0);
        if own >= ALWAYS && self.free.available_permits() < KEPT_FREE {
            return None;
        }
        let permit = Arc::clone(&self.free).try_acquire_owned().ok()?;
        held.insert(reader.to_owned(), own + 1);
        Some(Place {
            reader: reader.to_owned(),
            held: Arc::clone(&self.held),
            _permit: permit,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut held = lock(&self.held);
        if let Some(own) = held.get_mut(&self.reader) {
            *own -= 1;
            if *own == 0 {
                held.remove(&self.reader);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ALWAYS, KEPT_FREE, Listeners, MOST, Place, lock};

    fn many(listeners: &Listeners, reader: &str, count: usize) -> Vec<Place> {
        (0..count).map_while(|_| listeners.place(reader)).collect()
    }

    #[test]
    fn on_a_quiet_server_nobody_is_refused() {
        let listeners = Listeners::default();
        let downloads = many(&listeners, "ann", 10);
        let others = many(&listeners, "bob", 10);
        assert_eq!((downloads.len(), others.len()), (10, 10));
        assert!(listeners.place("ann").is_some(), "playing while ten files download");
    }

    #[test]
    fn one_reader_leaves_the_last_places_to_others() {
        let listeners = Listeners::default();
        let greedy = many(&listeners, "ann", MOST);
        assert_eq!(greedy.len(), MOST - KEPT_FREE + 1);
        let others = ["bob", "cleo", "dan"].map(|reader| many(&listeners, reader, MOST));
        assert_eq!(others.map(|own| own.len()), [ALWAYS; 3]);
    }

    #[test]
    fn a_full_server_refuses_everyone() {
        let listeners = Listeners::default();
        let readers: Vec<_> = (0..MOST).map(|at| listeners.place(&at.to_string())).collect();
        assert!(readers.iter().all(Option::is_some));
        assert!(listeners.place("one more").is_none());
        drop(readers);
        assert!(listeners.place("one more").is_some());
        assert!(lock(&listeners.held).is_empty(), "a place that ended is still counted");
    }

    #[test]
    fn places_that_end_count_no_longer() {
        let listeners = Listeners::default();
        let mut own = many(&listeners, "ann", 10);
        let _others: Vec<_> = (0..40).map(|at| listeners.place(&at.to_string())).collect();
        assert!(listeners.place("ann").is_none());
        own.truncate(ALWAYS - 1);
        assert!(listeners.place("ann").is_some());
    }
}

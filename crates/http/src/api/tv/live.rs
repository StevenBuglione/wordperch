use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use wordperch_contract::types::DisplayStateInput;
use wordperch_reading_api::remote::Report;

use super::near::Phones;

const MOST_HELD: usize = 512;
const HELD_BY_A_READER: usize = 12;
const HELD_BY_A_TV: usize = 3;

#[derive(Debug, Clone)]
pub struct Closing(Arc<watch::Sender<bool>>);

impl Default for Closing {
    fn default() -> Self {
        Self(Arc::new(watch::Sender::new(false)))
    }
}

impl Closing {
    pub fn begin(&self) {
        self.0.send_replace(true);
    }

    pub(in crate::api) async fn begun(&self) {
        let mut told = self.0.subscribe();
        drop(told.wait_for(|closing| *closing).await);
    }
}

#[derive(Debug)]
pub(super) struct Line {
    changed: watch::Sender<u64>,
    places: Arc<Semaphore>,
}

pub(super) struct Place(#[expect(dead_code, reason = "held until the request ends")] [OwnedSemaphorePermit; 2]);

impl Line {
    fn new(places: usize, version: u64) -> Self {
        Self {
            changed: watch::Sender::new(version),
            places: Arc::new(Semaphore::new(places)),
        }
    }

    pub(super) fn version(&self) -> u64 {
        *self.changed.borrow()
    }

    pub(super) async fn moved_from(&self, version: u64) {
        let mut told = self.changed.subscribe();
        drop(told.wait_for(|now| *now != version).await);
    }
}

#[derive(Default)]
struct Shown {
    state: Option<Arc<DisplayStateInput>>,
    report: Option<Report>,
}

pub(super) struct Tv {
    reader: String,
    pub(super) line: Line,
    shown: Mutex<Shown>,
}

pub(in crate::api) struct Live {
    boot: String,
    count: AtomicU64,
    held: Arc<Semaphore>,
    readers: Mutex<HashMap<String, Arc<Line>>>,
    tvs: Mutex<HashMap<String, Arc<Tv>>>,
    pub(super) phones: Phones,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Live")
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Live {
    fn default() -> Self {
        let boot = wordperch_store::uuid().unwrap_or_else(|_| wordperch_store::now().to_string());
        Self {
            boot: boot.chars().take(8).collect(),
            count: AtomicU64::new(1),
            held: Arc::new(Semaphore::new(MOST_HELD)),
            readers: Mutex::default(),
            tvs: Mutex::default(),
            phones: Phones::default(),
        }
    }
}

impl Live {
    pub(super) fn boot(&self) -> &str {
        &self.boot
    }

    fn next(&self) -> u64 {
        self.count.fetch_add(1, Ordering::Relaxed)
    }

    pub(super) fn reader(&self, id: &str) -> Arc<Line> {
        let mut readers = lock(&self.readers);
        if let Some(line) = readers.get(id) {
            return Arc::clone(line);
        }
        let line = Arc::new(Line::new(HELD_BY_A_READER, self.next()));
        readers.insert(id.to_owned(), Arc::clone(&line));
        line
    }

    pub(super) fn tv(&self, device: &str, reader: &str) -> Arc<Tv> {
        let mut tvs = lock(&self.tvs);
        if let Some(tv) = tvs.get(device).filter(|tv| tv.reader == reader) {
            return Arc::clone(tv);
        }
        let tv = Arc::new(Tv {
            reader: reader.to_owned(),
            line: Line::new(HELD_BY_A_TV, self.next()),
            shown: Mutex::default(),
        });
        tvs.insert(device.to_owned(), Arc::clone(&tv));
        tv
    }

    pub(super) fn place(&self, line: &Line) -> Option<Place> {
        let all = Arc::clone(&self.held).try_acquire_owned().ok()?;
        let own = Arc::clone(&line.places).try_acquire_owned().ok()?;
        Some(Place([all, own]))
    }

    pub(super) fn state(&self, device: &str, reader: &str) -> Option<Arc<DisplayStateInput>> {
        let tvs = lock(&self.tvs);
        let tv = tvs.get(device).filter(|tv| tv.reader == reader)?;
        lock(&tv.shown).state.clone()
    }

    pub(super) fn shows(&self, device: &str, reader: &str, state: Option<DisplayStateInput>) {
        let tv = self.tv(device, reader);
        *lock(&tv.shown) = Shown {
            state: state.map(Arc::new),
            report: None,
        };
        self.told(reader);
    }

    pub(super) fn reported(&self, device: &str, reader: &str, report: Report) {
        let tv = self.tv(device, reader);
        let mut shown = lock(&tv.shown);
        let news = shown.state.is_some() || shown.report.as_ref() != Some(&report);
        *shown = Shown {
            state: None,
            report: Some(report),
        };
        drop(shown);
        if news {
            self.told(reader);
        }
    }

    pub(in crate::api) fn told(&self, reader: &str) {
        let line = lock(&self.readers).get(reader).map(Arc::clone);
        if let Some(line) = line {
            line.changed.send_replace(self.next());
        }
    }

    pub(super) fn asked(&self, device: &str) {
        let tv = lock(&self.tvs).get(device).map(Arc::clone);
        if let Some(tv) = tv {
            tv.line.changed.send_replace(self.next());
        }
    }

    fn drop_where(&self, reader: &str, ended: impl Fn(&str) -> bool) {
        lock(&self.tvs).retain(|device, tv| {
            if tv.reader != reader || !ended(device) {
                return true;
            }
            tv.line.changed.send_replace(self.next());
            false
        });
        self.told(reader);
    }

    pub(in crate::api) fn ended(&self, reader: &str, device: &str) {
        self.drop_where(reader, |known| known == device);
    }

    pub(in crate::api) fn all_ended(&self, reader: &str) {
        self.drop_where(reader, |_| true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_change_between_two_requests_is_never_missed() {
        let live = Live::default();
        let phone = live.reader("ann");
        let seen = phone.version();
        live.told("ann");
        phone.moved_from(seen).await;
        assert_ne!(phone.version(), seen);
        live.told("bob");
        assert_eq!(live.reader("ann").version(), phone.version());
    }

    #[test]
    fn one_reader_cannot_take_every_place() {
        let live = Live::default();
        let ann = live.reader("ann");
        let held: Vec<_> = (0..HELD_BY_A_READER).map(|_| live.place(&ann).unwrap()).collect();
        assert!(live.place(&ann).is_none());
        assert!(live.place(&live.reader("bob")).is_some());
        drop(held);
        assert!(live.place(&ann).is_some());
    }

    #[test]
    fn a_tv_never_shows_another_reader_what_it_showed() {
        let live = Live::default();
        let state = DisplayStateInput {
            mode: "home".into(),
            title: Some("Ann's book".into()),
            ..DisplayStateInput::default()
        };
        live.shows("tv", "ann", Some(state));
        assert!(live.state("tv", "ann").is_some());
        assert!(live.state("tv", "bob").is_none());
        live.tv("tv", "bob");
        assert!(live.state("tv", "bob").is_none());
        assert!(live.state("tv", "ann").is_none());
        live.shows("tv", "bob", Some(DisplayStateInput::default()));
        live.shows("other", "bob", Some(DisplayStateInput::default()));
        live.ended("bob", "tv");
        assert!(live.state("tv", "bob").is_none());
        assert!(live.state("other", "bob").is_some());
        live.all_ended("bob");
        assert!(live.state("other", "bob").is_none());
    }

    #[tokio::test]
    async fn stopping_the_server_lets_go_of_everyone_who_waits() {
        let closing = Closing::default();
        let ending = closing.clone();
        let waiting = tokio::spawn(async move { ending.begun().await });
        closing.begin();
        waiting.await.unwrap();
        closing.begun().await;
    }
}

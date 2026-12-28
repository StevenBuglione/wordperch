use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::time::Instant;
use wordperch_accounts_api::display::Lent;
use wordperch_contract::types::DisplayStateInput;
use wordperch_reading_api::remote::Report;

use super::lent::Asked;
use super::near::Phones;
use super::turn::Asks;
use crate::api::changes::Change;

const MOST_HELD: usize = 512;
const HELD_BY_A_READER: usize = 12;
const HELD_BY_A_TV: usize = 3;
pub(in crate::api) const APART: Duration = Duration::from_secs(5);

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct News {
    shelf: u64,
    place: u64,
}

#[derive(Debug, Default)]
struct Pace {
    told: Option<Instant>,
    owed: bool,
}

#[derive(Debug)]
pub(in crate::api) struct Line {
    changed: watch::Sender<u64>,
    news: watch::Sender<News>,
    pace: Mutex<Pace>,
    places: Arc<Semaphore>,
}

pub(super) struct Place(#[expect(dead_code, reason = "held until the request ends")] [OwnedSemaphorePermit; 2]);

impl Line {
    fn new(places: usize, version: u64) -> Self {
        Self {
            changed: watch::Sender::new(version),
            news: watch::Sender::default(),
            pace: Mutex::default(),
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

    fn shelf_changes(&self) {
        self.news.send_modify(|news| news.shelf += 1);
    }

    fn shelf_changes_again(self: &Arc<Self>) {
        let mut pace = lock(&self.pace);
        if pace.owed {
            return;
        }
        let now = Instant::now();
        let due = pace.told.map(|told| told + APART).filter(|due| *due > now);
        pace.owed = due.is_some();
        let Some(due) = due else {
            pace.told = Some(now);
            drop(pace);
            return self.shelf_changes();
        };
        drop(pace);
        let line = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep_until(due).await;
            *lock(&line.pace) = Pace {
                told: Some(due),
                owed: false,
            };
            line.shelf_changes();
        });
    }
}

#[derive(Default)]
struct Shown {
    state: Option<Arc<DisplayStateInput>>,
    report: Option<Report>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Said(Option<Lent>);

pub(super) struct Tv {
    reader: String,
    pub(super) line: Line,
    shown: Mutex<Shown>,
    said: Mutex<Option<Said>>,
}

impl Tv {
    pub(super) fn knows(&self, ai: Option<Lent>) -> bool {
        lock(&self.said).is_none_or(|said| said == Said(ai))
    }

    pub(super) fn says(&self, ai: Option<Lent>) {
        *lock(&self.said) = Some(Said(ai));
    }
}

pub(in crate::api) struct Live {
    boot: String,
    count: AtomicU64,
    held: Arc<Semaphore>,
    readers: Mutex<HashMap<String, Arc<Line>>>,
    tvs: Mutex<HashMap<String, Arc<Tv>>>,
    pub(super) phones: Phones,
    pub(super) asks: Asks,
    pub(super) lent: Asked,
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
            asks: Asks::default(),
            lent: Asked::default(),
        }
    }
}

impl Live {
    pub(super) fn boot(&self) -> &str {
        &self.boot
    }

    fn marked(&self, news: News) -> String {
        format!("{}-{}-{}", self.boot, news.shelf, news.place)
    }

    pub(in crate::api) fn mark(&self, line: &Line) -> String {
        self.marked(*line.news.borrow())
    }

    pub(in crate::api) async fn marked_other_than(&self, line: &Line, known: &str) -> String {
        let mut news = line.news.subscribe();
        let now = news.wait_for(|now| self.marked(*now) != known).await;
        now.map_or_else(|_| known.to_owned(), |now| self.marked(*now))
    }

    pub(in crate::api) fn changed(&self, reader: &str, change: Change) -> Option<String> {
        let line = lock(&self.readers).get(reader).map(Arc::clone)?;
        let mut mark = String::new();
        line.news.send_modify(|news| match change {
            Change::Shelf => {
                news.shelf += 1;
                mark = format!("{}-{}-", self.boot, news.shelf);
            }
            Change::Place => {
                news.place += 1;
                mark = format!("{}--{}", self.boot, news.place);
            }
        });
        Some(mark)
    }

    pub(in crate::api) fn changed_for_all_but(&self, reader: Option<&str>, change: Change) {
        for id in self.known() {
            if Some(id.as_str()) != reader {
                let _nobody_waits = self.changed(&id, change);
            }
        }
    }

    pub(in crate::api) fn shelf_changes_by_itself(&self, reader: &str) {
        let line = lock(&self.readers).get(reader).map(Arc::clone);
        if let Some(line) = line {
            line.shelf_changes_again();
        }
    }

    pub(in crate::api) fn shelves_change_by_themselves(&self) {
        for id in self.known() {
            self.shelf_changes_by_itself(&id);
        }
    }

    fn known(&self) -> Vec<String> {
        lock(&self.readers).keys().cloned().collect()
    }

    fn next(&self) -> u64 {
        self.count.fetch_add(1, Ordering::Relaxed)
    }

    pub(in crate::api) fn reader(&self, id: &str) -> Arc<Line> {
        let mut readers = lock(&self.readers);
        if let Some(line) = readers.get(id) {
            return Arc::clone(line);
        }
        let line = Arc::new(Line::new(HELD_BY_A_READER, 1));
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
            said: Mutex::default(),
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
            line.changed.send_modify(|version| *version += 1);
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

    #[tokio::test]
    async fn a_number_never_tells_of_another_reader() {
        let live = Live::default();
        let (ann, bob) = (live.reader("ann"), live.reader("bob"));
        let (known, version) = (live.mark(&ann), ann.version());
        assert_ne!(live.changed("bob", Change::Shelf), None);
        live.told("bob");
        assert_eq!((live.mark(&ann), ann.version()), (known.clone(), version));
        let own = [Change::Shelf, Change::Place].map(|change| live.changed("ann", change).unwrap());
        assert_eq!(own, [format!("{}-1-", live.boot), format!("{}--1", live.boot)]);
        assert_eq!(live.marked_other_than(&ann, &known).await, format!("{}-1-1", live.boot));
        assert_ne!(live.mark(&ann), live.mark(&bob));
        assert_eq!(live.changed("carol", Change::Shelf), None, "nobody of hers is waiting");
        assert_eq!(live.reader("carol").version(), live.reader("dan").version());
        live.told("ann");
        assert_eq!(ann.version(), version + 1);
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

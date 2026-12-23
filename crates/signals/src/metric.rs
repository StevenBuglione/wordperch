use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use crate::event::Outcome;
use crate::record::micros;
use crate::word::{Label, Name};

pub const BOUNDS: [u64; 14] = [
    5, 10, 25, 50, 75, 100, 250, 500, 750, 1_000, 2_500, 5_000, 7_500, 10_000,
];
const CELLS: usize = BOUNDS.len() + 1;
const SERIES: usize = 4_096;

pub const REQUESTS: &str = "http.server.request.duration";
pub const READS: &str = "read";
pub const WRITES: &str = "write";
pub const DATABASE: &str = "db.client.operation.duration";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum What {
    Label(Label),
    Name(Name),
}

impl What {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Label(label) => label.as_str(),
            Self::Name(name) => name.as_str(),
        }
    }
}

impl From<Label> for What {
    fn from(label: Label) -> Self {
        Self::Label(label)
    }
}

impl From<Name> for What {
    fn from(name: Name) -> Self {
        Self::Name(name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Series {
    metric: Label,
    what: What,
    result: Label,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Histogram {
    pub count: u64,
    pub sum: Duration,
    pub longest: Duration,
    pub cells: [u64; CELLS],
}

fn cell(took: Duration) -> usize {
    let millis = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
    BOUNDS.partition_point(|bound| *bound < millis)
}

impl Histogram {
    fn add(&mut self, took: Duration) {
        self.count += 1;
        self.sum += took;
        self.longest = self.longest.max(took);
        if let Some(count) = self.cells.get_mut(cell(took)) {
            *count += 1;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub metric: Label,
    pub what: What,
    pub result: Label,
    pub values: Histogram,
}

static SEEN: LazyLock<Mutex<HashMap<Series, Histogram>>> = LazyLock::new(Mutex::default);

#[derive(Debug, Default)]
struct Shared {
    count: AtomicU64,
    sum: AtomicU64,
    longest: AtomicU64,
    cells: [AtomicU64; CELLS],
}

impl Shared {
    const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            longest: AtomicU64::new(0),
            cells: [const { AtomicU64::new(0) }; CELLS],
        }
    }

    fn add(&self, took: Duration) {
        let micros = micros(took);
        self.count.fetch_add(1, Ordering::Relaxed);
        self.sum.fetch_add(micros, Ordering::Relaxed);
        self.longest.fetch_max(micros, Ordering::Relaxed);
        if let Some(count) = self.cells.get(cell(took)) {
            count.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn take(&self) -> Histogram {
        let mut cells = [0; CELLS];
        for (to, from) in cells.iter_mut().zip(&self.cells) {
            *to = from.swap(0, Ordering::Relaxed);
        }
        Histogram {
            count: self.count.swap(0, Ordering::Relaxed),
            sum: Duration::from_micros(self.sum.swap(0, Ordering::Relaxed)),
            longest: Duration::from_micros(self.longest.swap(0, Ordering::Relaxed)),
            cells,
        }
    }
}

static READ: Shared = Shared::new();
static WRITE: Shared = Shared::new();

pub fn read(took: Duration) {
    READ.add(took);
    crate::trace::queried(took);
}

pub fn write(took: Duration) {
    WRITE.add(took);
    crate::trace::queried(took);
}

fn add(series: Series, took: Duration) {
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.len() < SERIES || seen.contains_key(&series) {
        seen.entry(series).or_default().add(took);
    }
}

pub fn observe(metric: &'static str, what: impl Into<What>, outcome: Outcome, took: Duration) {
    add(
        Series {
            metric: Label::new(metric),
            what: what.into(),
            result: outcome.label(),
        },
        took,
    );
}

const fn class(status: u16) -> Label {
    Label::new(match status {
        500.. => "5xx",
        400..=499 => "4xx",
        300..=399 => "3xx",
        200..=299 => "2xx",
        0..=199 => "1xx",
    })
}

pub fn request(route: Label, status: u16, took: Duration) {
    add(
        Series {
            metric: Label::new(REQUESTS),
            what: What::Label(route),
            result: class(status),
        },
        took,
    );
}

pub fn take() -> Vec<Sample> {
    let seen = std::mem::take(&mut *SEEN.lock().unwrap_or_else(PoisonError::into_inner));
    let database = [(READS, READ.take()), (WRITES, WRITE.take())];
    let database = database.into_iter().map(|(what, values)| Sample {
        metric: Label::new(DATABASE),
        what: What::Label(Label::new(what)),
        result: Outcome::Done.label(),
        values,
    });
    seen.into_iter()
        .map(|(series, values)| Sample {
            metric: series.metric,
            what: series.what,
            result: series.result,
            values,
        })
        .chain(database)
        .filter(|sample| sample.values.count > 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timings_are_counted_by_route_and_taken_once() {
        let route = Label::new("/api/v2/books/{id}");
        request(route, 200, Duration::from_millis(3));
        request(route, 204, Duration::from_millis(80));
        request(route, 503, Duration::from_secs(20));
        read(Duration::from_micros(40));
        let mut taken = take();
        taken.sort_by_key(|sample| (sample.metric, sample.result));
        let counts: Vec<_> = taken
            .iter()
            .map(|s| (s.metric.as_str(), s.what.as_str(), s.result.as_str(), s.values.count))
            .collect();
        assert_eq!(
            counts,
            [
                (DATABASE, READS, "done", 1),
                (REQUESTS, "/api/v2/books/{id}", "2xx", 2),
                (REQUESTS, "/api/v2/books/{id}", "5xx", 1),
            ]
        );
        assert_eq!(taken[1].values.cells[0], 1);
        assert_eq!(taken[1].values.cells[5], 1);
        assert_eq!(taken[2].values.cells[14], 1);
        assert_eq!(taken[1].values.longest, Duration::from_millis(80));
        assert_eq!(take(), []);
    }
}

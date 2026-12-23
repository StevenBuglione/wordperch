use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, RwLock};

use tokio::sync::Notify;

use crate::record::{Field, Level, Record, now};

pub const RECORDS: usize = 4_096;
pub const BYTES: usize = 8 * 1024 * 1024;
const PER_MINUTE: u32 = 600;

#[derive(Debug)]
struct Consent {
    reader: Box<str>,
    until: AtomicI64,
}

#[derive(Debug, Clone)]
pub struct Development(Arc<Consent>);

impl Development {
    pub fn reader(&self) -> &str {
        &self.0.reader
    }

    pub fn lasts(&self) -> bool {
        self.0.until.load(Ordering::Relaxed) > now()
    }

    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self(Arc::new(Consent {
            reader: "reader".into(),
            until: AtomicI64::new(i64::MAX),
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Forget {
    Reader(String),
    Thread { reader: String, thread: String },
    Mention { reader: String, texts: Vec<String> },
    Book { reader: String, book: String },
}

#[derive(Debug, Default)]
struct Queue {
    records: VecDeque<Record>,
    bytes: usize,
    forgets: Vec<Forget>,
    minute: i64,
    spent: u32,
}

#[derive(Debug, Default)]
pub struct Drained {
    pub records: Vec<Record>,
    pub forgets: Vec<Forget>,
    pub lost: u64,
}

#[derive(Debug, Default)]
struct Hub {
    queue: Mutex<Queue>,
    lost: AtomicU64,
    waiting: Notify,
    exporting: AtomicBool,
    any: AtomicBool,
    consents: RwLock<HashMap<Box<str>, Development>>,
}

static HUB: LazyLock<Hub> = LazyLock::new(Hub::default);

fn queue() -> MutexGuard<'static, Queue> {
    HUB.queue.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn send(record: impl Into<Record>) {
    let record = record.into();
    let everyday = match &record.level {
        Level::Everyday => true,
        Level::Development { reader } => {
            if development(reader).is_none() {
                return;
            }
            false
        }
    };
    if everyday
        && record
            .fields
            .iter()
            .any(|(_, field)| matches!(field, Field::Content(_) | Field::Id(_)))
    {
        return;
    }
    if !record.stored && !exporting() {
        return;
    }
    let weight = record.weight();
    let mut queue = queue();
    if everyday && record.stored {
        let minute = now() / 60_000;
        if queue.minute != minute {
            queue.minute = minute;
            queue.spent = 0;
        }
        if queue.spent >= PER_MINUTE {
            HUB.lost.fetch_add(1, Ordering::Relaxed);
            return;
        }
        queue.spent += 1;
    }
    while queue.records.len() >= RECORDS || queue.bytes + weight > BYTES {
        let Some(oldest) = queue.records.pop_front() else { break };
        queue.bytes = queue.bytes.saturating_sub(oldest.weight());
        HUB.lost.fetch_add(1, Ordering::Relaxed);
    }
    queue.bytes += weight;
    queue.records.push_back(record);
    let half = queue.records.len() >= RECORDS / 2 || queue.bytes >= BYTES / 2;
    drop(queue);
    if half {
        HUB.waiting.notify_one();
    }
}

pub fn forget(what: Forget) {
    if let Forget::Book { reader, book } = &what {
        crate::turn::quiet(reader, book);
    }
    let mut queue = queue();
    match &what {
        Forget::Reader(gone) => {
            queue.records.retain(|record| {
                !matches!(&record.level, Level::Development { reader } if **reader == **gone)
                    && record.reporter.as_ref().is_none_or(|from| *from.reader != **gone)
            });
        }
        Forget::Thread { thread, .. } => {
            queue
                .records
                .retain(|record| record.thread.as_deref() != Some(thread.as_str()));
        }
        Forget::Mention { .. } | Forget::Book { .. } => {}
    }
    queue.bytes = queue.records.iter().map(Record::weight).sum();
    queue.forgets.push(what);
    drop(queue);
    HUB.waiting.notify_one();
}

pub fn drain() -> Drained {
    let mut queue = queue();
    queue.bytes = 0;
    Drained {
        records: std::mem::take(&mut queue.records).into(),
        forgets: std::mem::take(&mut queue.forgets),
        lost: HUB.lost.swap(0, Ordering::Relaxed),
    }
}

pub fn waiting() -> usize {
    queue().records.len()
}

pub async fn pressed() {
    HUB.waiting.notified().await;
}

pub fn export(on: bool) {
    HUB.exporting.store(on, Ordering::Relaxed);
}

pub fn exporting() -> bool {
    HUB.exporting.load(Ordering::Relaxed)
}

pub fn developing() -> bool {
    HUB.any.load(Ordering::Relaxed)
}

pub fn develop(consents: impl IntoIterator<Item = (String, i64)>) {
    let mut held = HUB.consents.write().unwrap_or_else(PoisonError::into_inner);
    let next: HashMap<Box<str>, Development> = consents
        .into_iter()
        .map(|(reader, until)| {
            let reader: Box<str> = reader.into();
            let kept = held.remove(&reader).unwrap_or_else(|| {
                Development(Arc::new(Consent {
                    reader: reader.clone(),
                    until: AtomicI64::new(until),
                }))
            });
            kept.0.until.store(until, Ordering::Relaxed);
            (reader, kept)
        })
        .collect();
    for ended in held.values() {
        ended.0.until.store(0, Ordering::Relaxed);
    }
    HUB.any.store(!next.is_empty(), Ordering::Relaxed);
    *held = next;
}

pub fn development(reader: &str) -> Option<Development> {
    if !developing() {
        return None;
    }
    HUB.consents
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(reader)
        .filter(|development| development.lasts())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Failed, Started};
    use crate::word::{Content, Id, Name};
    use std::time::Duration;

    fn started() -> Started {
        Started {
            version: Name::of("1.0.0"),
            took: Duration::from_millis(5),
        }
    }

    #[test]
    fn a_full_queue_drops_the_oldest_and_counts_it() {
        develop([("ann".to_owned(), i64::MAX)]);
        let ann = development("ann").unwrap();
        for at in 0..RECORDS + 10 {
            send(Record::development(&ann, "test").with("at", i64::try_from(at).unwrap()));
        }
        assert_eq!(waiting(), RECORDS);
        let drained = drain();
        assert_eq!(drained.lost, 10);
        assert_eq!(drained.records[0].fields()[0].1, Field::Number(10));
        for _ in 0..20 {
            send(Failed::of(&ann, "answer", &"x".repeat(1024 * 1024)));
        }
        let drained = drain();
        assert!(drained.records.iter().map(Record::weight).sum::<usize>() <= BYTES);
    }

    #[test]
    fn a_storm_of_failures_is_capped_each_minute() {
        for _ in 0..PER_MINUTE * 3 {
            send(started());
        }
        let drained = drain();
        assert!(drained.records.len() <= usize::try_from(PER_MINUTE).unwrap() * 2);
        assert!(drained.lost >= u64::from(PER_MINUTE));
    }

    #[test]
    fn an_everyday_record_never_holds_content_or_ids() {
        develop([("ann".to_owned(), i64::MAX)]);
        let ann = development("ann").unwrap();
        let content = Content::of(&ann, "Call me Ishmael.");
        send(Record::everyday("test").with("text", Field::Content(content)));
        let id = Id::of(&ann, "3f2504e0-4f89-41d3-9a0c-0305e82c3301").unwrap();
        send(Record::everyday("test").with("book", Field::Id(id)));
        assert_eq!(waiting(), 0);
    }

    #[test]
    fn nothing_is_recorded_for_a_reader_once_their_mode_ends() {
        develop([("ann".to_owned(), i64::MAX), ("bo".to_owned(), 1)]);
        assert!(development("bo").is_none(), "its time is over");
        assert!(development("cy").is_none(), "never turned on");
        let ann = development("ann").unwrap();
        let written = || Record::development(&ann, "test");
        send(written());
        assert_eq!(drain().records.len(), 1);
        develop([]);
        assert!(!ann.lasts(), "a turn that is still running stops recording");
        send(written());
        assert_eq!(waiting(), 0);
    }

    #[test]
    fn forgetting_reaches_what_still_waits() {
        develop([("ann".to_owned(), i64::MAX)]);
        let ann = development("ann").unwrap();
        let mut about = Record::development(&ann, "test");
        about.thread = Some("t1".into());
        send(about);
        send(Record::development(&ann, "test"));
        forget(Forget::Thread {
            reader: "ann".to_owned(),
            thread: "t1".to_owned(),
        });
        assert_eq!(waiting(), 1);
        forget(Forget::Reader("ann".to_owned()));
        let drained = drain();
        assert!(drained.records.is_empty());
        assert_eq!(drained.forgets.len(), 2);
    }
}

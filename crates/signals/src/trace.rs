use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Duration;

use crate::hub::Development;
use crate::pace::{Pace, Stage, Timed};
use crate::record::micros;
use crate::why::{Kept, Why};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TraceId(u128);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanId(u64);

struct Seed {
    trace: u128,
    span: u64,
    next: AtomicU64,
}

static SEED: LazyLock<Seed> = LazyLock::new(|| {
    let mut bytes = [0; 24];
    if getrandom::fill(&mut bytes).is_err() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos());
        bytes = [0; 24];
        for (to, from) in bytes.iter_mut().zip(now.to_le_bytes()) {
            *to = from;
        }
    }
    let (trace, span) = bytes.split_at(16);
    Seed {
        trace: trace.iter().fold(0, |all, byte| (all << 8) | u128::from(*byte)),
        span: span.iter().fold(0, |all, byte| (all << 8) | u64::from(*byte)),
        next: AtomicU64::new(1),
    }
});

const fn mixed(value: u64) -> u64 {
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

impl TraceId {
    pub fn fresh() -> Self {
        let seed = &*SEED;
        let count = seed.next.fetch_add(1, Ordering::Relaxed);
        Self((seed.trace ^ (u128::from(mixed(count)) << 64 | u128::from(mixed(!count)))).max(1))
    }

    pub fn parse(text: &str) -> Option<Self> {
        hexadecimal(text, 32).filter(|id| *id != 0).map(Self)
    }
}

impl SpanId {
    pub fn fresh() -> Self {
        let seed = &*SEED;
        Self(mixed(seed.span ^ seed.next.fetch_add(1, Ordering::Relaxed)).max(1))
    }

    pub fn parse(text: &str) -> Option<Self> {
        hexadecimal(text, 16)
            .and_then(|id| u64::try_from(id).ok())
            .filter(|id| *id != 0)
            .map(Self)
    }
}

fn hexadecimal(text: &str, length: usize) -> Option<u128> {
    let plain = text.len() == length && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    plain.then(|| u128::from_str_radix(text, 16).ok())?
}

impl fmt::Display for TraceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl fmt::Debug for TraceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for SpanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Debug for SpanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Debug, Default)]
struct About {
    reader: Option<Box<str>>,
    book: Option<Box<str>>,
    quiet: AtomicBool,
    why: Kept,
    pace: Timed,
}

#[derive(Debug)]
struct Inner {
    trace: TraceId,
    span: SpanId,
    parent: Option<SpanId>,
    statements: AtomicU32,
    database: AtomicU64,
    development: OnceLock<Development>,
    about: Arc<About>,
}

#[derive(Debug, Clone)]
pub struct Trace(Arc<Inner>);

tokio::task_local! {
    static CURRENT: Trace;
}

impl Trace {
    fn new(trace: TraceId, parent: Option<SpanId>, about: Arc<About>) -> Self {
        Self(Arc::new(Inner {
            trace,
            span: SpanId::fresh(),
            parent,
            statements: AtomicU32::new(0),
            database: AtomicU64::new(0),
            development: OnceLock::new(),
            about,
        }))
    }

    pub fn fresh() -> Self {
        Self::new(TraceId::fresh(), None, Arc::default())
    }

    pub fn from_header(header: Option<&str>) -> Self {
        header.and_then(parsed).map_or_else(Self::fresh, |(trace, span)| {
            Self::new(trace, Some(span), Arc::default())
        })
    }

    #[must_use]
    pub fn child(&self) -> Self {
        self.next(Arc::clone(&self.0.about))
    }

    pub(crate) fn turn(&self, reader: Option<&str>, book: Option<&str>) -> Self {
        self.next(Arc::new(About {
            reader: reader.map(Into::into),
            book: book.map(Into::into),
            quiet: AtomicBool::new(false),
            why: Kept::default(),
            pace: Timed::default(),
        }))
    }

    fn next(&self, about: Arc<About>) -> Self {
        let child = Self::new(self.0.trace, Some(self.0.span), about);
        if let Some(development) = self.0.development.get() {
            child.develop(development.clone());
        }
        child
    }

    pub fn id(&self) -> TraceId {
        self.0.trace
    }

    pub fn span(&self) -> SpanId {
        self.0.span
    }

    pub fn parent(&self) -> Option<SpanId> {
        self.0.parent
    }

    pub fn header(&self) -> String {
        format!("00-{}-{}-01", self.0.trace, self.0.span)
    }

    pub fn develop(&self, development: Development) {
        drop(self.0.development.set(development));
    }

    pub fn development(&self) -> Option<&Development> {
        let quiet = self.0.about.quiet.load(Ordering::Acquire);
        let development = self.0.development.get().filter(|_| !quiet);
        development.filter(|development| development.lasts())
    }

    pub(crate) fn book(&self) -> Option<&str> {
        self.0.about.book.as_deref()
    }

    pub(crate) fn quiet(&self, reader: &str, book: &str) {
        let about = &self.0.about;
        if about.reader.as_deref() == Some(reader) && about.book.as_deref() == Some(book) {
            about.quiet.store(true, Ordering::Release);
        }
    }

    pub fn because(&self, why: Why) {
        self.0.about.why.set(Some(why));
    }

    pub fn otherwise(&self, why: Why) {
        self.0.about.why.fill(why);
    }

    pub fn starts_over(&self) {
        self.0.about.why.set(None);
        self.0.about.pace.clear();
    }

    pub fn took(&self, stage: Stage, took: Duration) {
        self.0.about.pace.took(stage, took);
    }

    pub fn pace(&self) -> Pace {
        self.0.about.pace.get()
    }

    pub fn why(&self) -> Option<Why> {
        self.0.about.why.get()
    }

    fn queried(&self, statements: u32, took: Duration) {
        self.0.statements.fetch_add(statements, Ordering::Relaxed);
        self.0.database.fetch_add(micros(took), Ordering::Relaxed);
    }

    pub fn database(&self) -> (u32, Duration) {
        (
            self.0.statements.load(Ordering::Relaxed),
            Duration::from_micros(self.0.database.load(Ordering::Relaxed)),
        )
    }

    pub async fn scope<F: Future>(self, work: F) -> F::Output {
        CURRENT.scope(self, work).await
    }

    pub fn within<T>(self, work: impl FnOnce() -> T) -> T {
        CURRENT.sync_scope(self, work)
    }
}

fn parsed(header: &str) -> Option<(TraceId, SpanId)> {
    let mut parts = header.split('-');
    let (version, trace, span, flags) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if version != "00" || flags.len() != 2 || parts.next().is_some() {
        return None;
    }
    Some((TraceId::parse(trace)?, SpanId::parse(span)?))
}

pub fn current() -> Option<Trace> {
    CURRENT.try_with(Clone::clone).ok()
}

pub(crate) fn queried(event: crate::event::Database) {
    let known = CURRENT.try_with(|trace| trace.queried(event.statements, event.took));
    if known.is_ok() && crate::hub::exporting() {
        crate::send(event);
    }
}

pub fn database<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let trace = current();
    move || inside(trace, || crate::metric::database(work))
}

pub fn inside<T>(trace: Option<Trace>, work: impl FnOnce() -> T) -> T {
    match trace {
        Some(trace) => trace.within(work),
        None => work(),
    }
}

pub fn carry<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let trace = current();
    async move {
        match trace {
            Some(trace) => trace.scope(work).await,
            None => work.await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

    #[test]
    fn the_apps_trace_goes_on_and_a_broken_one_starts_anew() {
        let trace = Trace::from_header(Some(SENT));
        assert_eq!(trace.id().to_string(), "4bf92f3577b34da6a3ce929d0e0e4736");
        assert_eq!(trace.parent().unwrap().to_string(), "00f067aa0ba902b7");
        assert!(trace.header().starts_with("00-4bf92f3577b34da6a3ce929d0e0e4736-"));
        for broken in [
            "",
            "00-0-0-01",
            "01-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            "00-00000000000000000000000000000000-00f067aa0ba902b7-01",
            "00-4BF92F3577B34DA6A3CE929D0E0E4736-00f067aa0ba902b7-01",
            "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01-x",
            "a password in the header",
        ] {
            let trace = Trace::from_header(Some(broken));
            assert!(trace.parent().is_none(), "{broken}");
            assert_eq!(trace.id().to_string().len(), 32);
        }
    }

    #[test]
    fn ids_differ() {
        let ids: std::collections::HashSet<_> = (0..10_000).map(|_| (TraceId::fresh(), SpanId::fresh())).collect();
        assert_eq!(ids.len(), 10_000);
    }

    fn seen() -> Option<TraceId> {
        current().map(|trace| trace.id())
    }

    fn asked() {
        crate::metric::read();
        crate::metric::write(Duration::from_millis(3));
    }

    #[tokio::test]
    async fn spawned_and_blocking_work_keeps_the_trace() {
        assert!(current().is_none());
        let trace = Trace::fresh();
        let id = trace.id();
        trace
            .clone()
            .scope(async {
                assert_eq!(current().unwrap().id(), id);
                let spawned = tokio::spawn(carry(std::future::poll_fn(|_| std::task::Poll::Ready(seen()))))
                    .await
                    .unwrap();
                assert_eq!(spawned, Some(id));
                tokio::task::spawn_blocking(database(asked)).await.unwrap();
            })
            .await;
        assert_eq!(trace.database().0, 2);
        let child = trace.child();
        assert_eq!((child.id(), child.parent()), (id, Some(trace.span())));
    }
}

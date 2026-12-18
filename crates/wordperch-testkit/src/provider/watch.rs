//! What a provider shows outside its results while a check runs (Kotlin `SecretWatch` and `LogWatch`): every
//! `tracing` event and span field at every level, and every result and failure the check saw. After each check none of
//! it may hold a secret: a sign-in code, a key or a token.
//!
//! Kotlin also captured standard output; the workspace denies printing (`print_stdout`, `print_stderr`), so `tracing`
//! is the only place a Rust provider can write. The capture is process-wide, which suits nextest's process per test; under
//! `cargo test` it also sees other tests' events, which can only make the check stricter.

#![allow(clippy::expect_used, reason = "a poisoned capture is a failed test")]

use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

static LOGGED: Mutex<String> = Mutex::new(String::new());
static INSTALLED: OnceLock<bool> = OnceLock::new();

struct Fields<'a>(&'a mut String);

impl Visit for Fields<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let _ = write!(self.0, " {}={value:?}", field.name());
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        let _ = write!(self.0, " {}={value}", field.name());
    }
}

/// Records every event and span field into [`LOGGED`].
struct Capture;

impl Capture {
    fn keep(text: &str) {
        LOGGED.lock().expect("capture").push_str(text);
    }
}

impl Subscriber for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, span: &Attributes<'_>) -> Id {
        let mut text = String::from(span.metadata().name());
        span.record(&mut Fields(&mut text));
        text.push('\n');
        Self::keep(&text);
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, values: &Record<'_>) {
        let mut text = String::new();
        values.record(&mut Fields(&mut text));
        text.push('\n');
        Self::keep(&text);
    }

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut text = String::from(event.metadata().target());
        event.record(&mut Fields(&mut text));
        text.push('\n');
        Self::keep(&text);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// Everything a check saw, logs included, checked at the end for secrets.
#[derive(Debug, Default)]
pub struct SecretWatch {
    seen: Mutex<String>,
    /// Whether this process's events reach [`LOGGED`]; another global subscriber would keep them.
    capturing: bool,
}

impl SecretWatch {
    /// Starts watching: installs the capture once per process.
    pub fn new() -> Self {
        let capturing = *INSTALLED.get_or_init(|| tracing::subscriber::set_global_default(Capture).is_ok());
        Self {
            seen: Mutex::new(String::new()),
            capturing,
        }
    }

    /// Something the provider returned or failed with, as text.
    pub fn saw(&self, value: impl std::fmt::Debug) {
        let mut seen = self.seen.lock().expect("watch");
        let _ = writeln!(seen, "{value:?}");
    }

    /// Text the provider returned.
    pub fn saw_text(&self, value: &str) {
        let mut seen = self.seen.lock().expect("watch");
        seen.push_str(value);
        seen.push('\n');
    }

    /// Fails the check if any secret of six characters or more reached a log, a failure or a result.
    pub fn check(&self, secrets: &[String]) {
        let mut all = self.seen.lock().expect("watch").clone();
        all.push_str(&LOGGED.lock().expect("capture"));
        for secret in secrets.iter().filter(|s| s.chars().count() >= 6) {
            assert!(
                !all.contains(secret.as_str()),
                "a secret reached a log, a failure or a result"
            );
        }
    }

    /// Whether logs are watched in this process.
    pub const fn capturing(&self) -> bool {
        self.capturing
    }
}

use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock, PoisonError};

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

struct Capture;

impl Capture {
    fn keep(text: &str) {
        LOGGED.lock().unwrap_or_else(PoisonError::into_inner).push_str(text);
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

#[derive(Debug, Default)]
pub struct SecretWatch {
    seen: Mutex<String>,
    capturing: bool,
}

impl SecretWatch {
    pub fn new() -> Self {
        let capturing = *INSTALLED.get_or_init(|| tracing::subscriber::set_global_default(Capture).is_ok());
        Self {
            seen: Mutex::new(String::new()),
            capturing,
        }
    }

    pub fn saw(&self, value: impl std::fmt::Debug) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = writeln!(seen, "{value:?}");
    }

    pub fn saw_text(&self, value: &str) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.push_str(value);
        seen.push('\n');
    }

    pub fn check(&self, secrets: &[String]) {
        let mut all = self.seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
        all.push_str(&LOGGED.lock().unwrap_or_else(PoisonError::into_inner));
        for secret in secrets.iter().filter(|s| s.chars().count() >= 6) {
            assert!(
                !all.contains(secret.as_str()),
                "a secret reached a log, a failure or a result"
            );
        }
    }

    pub const fn capturing(&self) -> bool {
        self.capturing
    }
}

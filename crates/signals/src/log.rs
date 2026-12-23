use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::io::{self, Write};
use std::sync::{LazyLock, Mutex, PoisonError};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, fmt as lines};

use crate::event::{Logged, Panicked, Told};
use crate::record::Severity;
use crate::trace::current;
use crate::word::Label;
use crate::{clean, fault, send};

const PLACES: usize = 4_096;
const SAID: usize = 200;

type Place = (String, u32);

static SAYINGS: LazyLock<Mutex<HashMap<Place, &'static str>>> = LazyLock::new(Mutex::default);

fn kept(file: &str, line: u32, text: &str) -> Option<Label> {
    let mut held = SAYINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let place = (file.to_owned(), line);
    if let Some(known) = held.get(&place) {
        return Some(Label::new(known));
    }
    if held.len() >= PLACES || text.is_empty() || text.len() > SAID || clean::looks_secret(text) {
        return None;
    }
    let text: &'static str = Box::leak(text.to_owned().into_boxed_str());
    held.insert(place, text);
    Some(Label::new(text))
}

#[derive(Default)]
struct Heard {
    message: String,
    rest: String,
}

impl Visit for Heard {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.rest, " {}={value:?}", field.name());
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Seen;

fn severity(level: Level) -> Severity {
    match level {
        Level::ERROR => Severity::Error,
        Level::WARN => Severity::Warn,
        _ => Severity::Info,
    }
}

impl<S: Subscriber> Layer<S> for Seen {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let metadata = event.metadata();
        if !metadata.target().starts_with("wordperch") {
            return;
        }
        let trace = current();
        let development = trace.as_ref().and_then(|trace| trace.development());
        let severity = severity(*metadata.level());
        if severity == Severity::Info && development.is_none() {
            return;
        }
        let mut heard = Heard::default();
        event.record(&mut heard);
        let file = metadata.file().unwrap_or("unknown");
        let line = metadata.line().unwrap_or_default();
        if severity != Severity::Info {
            send(Logged {
                severity,
                file,
                line,
                said: kept(file, line, &heard.message),
                fault: (!heard.rest.is_empty()).then(|| fault::of(&heard.rest)),
            });
        }
        if let Some(development) = development {
            send(Told {
                development,
                severity,
                file,
                line,
                text: &format!("{}{}", heard.message, heard.rest),
            });
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Cleaned<W>(W);

impl<W: Write> Write for Cleaned<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let line = String::from_utf8_lossy(bytes);
        let line = clean::text(line.trim_end_matches('\n')).into_owned();
        match current() {
            Some(trace) => writeln!(self.0, "{line} trace={}", trace.id())?,
            None => writeln!(self.0, "{line}")?,
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lines<M>(pub M);

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Lines<M> {
    type Writer = Cleaned<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        Cleaned(self.0.make_writer())
    }
}

pub fn layers<M>(filter: EnvFilter, to: M) -> impl Subscriber + Send + Sync
where
    M: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    tracing_subscriber::registry()
        .with(filter)
        .with(lines::layer().with_ansi(false).with_writer(Lines(to)))
        .with(Seen)
}

pub fn start(filter: EnvFilter) {
    layers(filter, io::stderr).init();
    std::panic::set_hook(Box::new(panicked));
}

fn short(file: &str) -> &str {
    let library = file.split_once("/library/").filter(|_| file.starts_with('/'));
    let vendored = file
        .split_once("/registry/src/")
        .and_then(|(_, rest)| rest.split_once('/'));
    library.or(vendored).map_or(file, |(_, rest)| rest)
}

pub fn panicked(info: &std::panic::PanicHookInfo<'_>) {
    let (file, line) = info
        .location()
        .map_or(("unknown", 0), |place| (short(place.file()), place.line()));
    let words = info.payload().downcast_ref::<&'static str>().copied();
    drop(writeln!(
        io::stderr(),
        "ERROR the server hit a fault at {file}:{line}: {}",
        clean::text(words.unwrap_or("the details are left out"))
    ));
    if let Some(place) = kept(file, 0, file) {
        send(Panicked {
            file: place.as_str(),
            line,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::hub::{develop, development, drain};
    use crate::record::Record;
    use crate::trace::Trace;

    #[derive(Clone, Default)]
    struct Page(Arc<Mutex<Vec<u8>>>);

    impl Write for Page {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Page {
        type Writer = Self;

        fn make_writer(&'a self) -> Self {
            self.clone()
        }
    }

    fn warned(trace: &Trace, error: &str) -> (String, Vec<Record>) {
        let page = Page::default();
        tracing::subscriber::with_default(layers(EnvFilter::new("info"), page.clone()), || {
            trace.clone().within(|| {
                tracing::warn!(%error, password = "hunter2-horse", "the library didn't answer");
                tracing::info!("nothing to see");
            });
        });
        let text = String::from_utf8(page.0.lock().unwrap().clone()).unwrap();
        (text, drain().records)
    }

    const ERROR: &str = "timed out at http://ann:s3cretpw@home/ with Cookie: wordperch-reader=abc123def";

    #[test]
    fn a_line_is_clean_and_names_its_trace() {
        let trace = Trace::fresh();
        let (text, records) = warned(&trace, ERROR);
        assert!(text.contains("the library didn't answer"));
        assert_eq!(text.matches(&format!("trace={}", trace.id())).count(), 2);
        for secret in ["hunter2", "s3cretpw", "abc123def"] {
            assert!(!text.contains(secret), "{text}");
        }
        assert_eq!(records.len(), 1);
        let told = format!("{records:?}");
        assert!(told.contains("the library didn't answer") && told.contains("timed_out"));
        assert!(!told.contains("home") && !told.contains("hunter2"));
    }

    #[test]
    fn development_mode_keeps_the_whole_line_without_its_secrets() {
        develop([("ann".to_owned(), i64::MAX)]);
        let trace = Trace::fresh();
        trace.develop(development("ann").unwrap());
        let (_, records) = warned(&trace, ERROR);
        assert_eq!(records.len(), 3);
        let crate::record::Field::Content(content) = &records[1].fields()[2].1 else {
            unreachable!()
        };
        assert!(content.as_str().contains("timed out at"));
        for secret in ["hunter2", "s3cretpw", "abc123def"] {
            assert!(!content.as_str().contains(secret), "{}", content.as_str());
        }
    }

    #[test]
    fn a_fault_names_its_place_and_not_what_it_held() {
        let held = std::panic::take_hook();
        std::panic::set_hook(Box::new(panicked));
        let page = "Call me Ishmaël";
        drop(std::panic::catch_unwind(|| page.split_at(14).0.len()));
        std::panic::set_hook(held);
        let told = format!("{:?}", drain().records);
        assert!(told.contains("panic") && !told.contains("Ishma"), "{told}");
    }
}

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;

use crate::clean;
use crate::hub::Development;
use crate::record::{Record, Reporter, Severity};
use crate::trace::{SpanId, TraceId};
use crate::word::{Id, Label, Name};

pub const FRAMES: usize = 64;
pub const FRAME: usize = 400;

const SCREENS: &[&str] = &[
    "home",
    "library",
    "search",
    "book",
    "series",
    "author",
    "shelf",
    "reader",
    "focus",
    "page_slide",
    "page_curl",
    "page_fade",
    "page_scroll",
    "listen",
    "live_voice",
    "chats",
    "chat",
    "activity",
    "notebook",
    "note",
    "highlights",
    "study",
    "cards",
    "quiz",
    "recap",
    "stats",
    "inbox",
    "settings",
    "account",
    "devices",
    "connections",
    "plugins",
    "marketplace",
    "server",
    "setup",
    "sign_in",
    "pairing",
    "projects",
    "project",
    "offline",
    "tv_home",
    "tv_reader",
];

const PAGE_TURNS: &[&str] = &["page_slide", "page_curl", "page_fade", "page_scroll"];

const PLATFORMS: &[&str] = &["ios", "android", "web", "tv", "macos", "linux", "windows"];

const NATIVE: &[&str] = &[
    "SIGABRT",
    "SIGSEGV",
    "SIGBUS",
    "SIGILL",
    "SIGTRAP",
    "SIGFPE",
    "SIGKILL",
    "SIGSYS",
    "EXC_BAD_ACCESS",
    "EXC_CRASH",
    "EXC_RESOURCE",
    "EXC_BREAKPOINT",
    "EXC_GUARD",
    "ANR",
    "CRASH",
    "CRASH_NATIVE",
    "LOW_MEMORY",
    "SIGNALED",
];

fn known(list: &'static [&'static str], text: &str) -> Label {
    list.iter()
        .find(|known| **known == text)
        .map_or(Label::new("other"), |known| Label::new(known))
}

pub fn screen(text: &str) -> Label {
    known(SCREENS, text)
}

pub fn part_of_reader(screen: &str) -> bool {
    PAGE_TURNS.contains(&screen)
}

pub fn platform(text: &str) -> Label {
    known(PLATFORMS, text)
}

fn identifier(text: &str) -> bool {
    let long = |part: &str| part.len() >= 20 && part.bytes().any(|b| b.is_ascii_digit());
    !text.is_empty()
        && text.len() <= 120
        && !text.split(['.', '_', '$', '<', '>']).any(long)
        && !clean::looks_secret(text)
}

pub fn error_type(text: &str) -> Name {
    let class = text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && ["Error", "Exception", "Failure"].iter().any(|end| text.ends_with(end));
    if NATIVE.contains(&text) || (class && identifier(text)) {
        return Name::of(text);
    }
    Name::of("other")
}

struct Shapes {
    dart: Regex,
    java: Regex,
    native: Regex,
    web: Regex,
    ours: Regex,
}

static SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    let rule = |pattern: &str| Regex::new(pattern).unwrap_or_else(|_| unreachable!());
    Shapes {
        dart: rule(
            r"^(?:#[0-9]+\s+)?(?:new )?([A-Za-z0-9_.$<>=\[\]]+)\s+\(((?:package|dart):[A-Za-z0-9_./-]+):([0-9]+)(?::([0-9]+))?\)$",
        ),
        java: rule(r"^(?:at )?([A-Za-z0-9_.$<>]+)\(([A-Za-z0-9_]+\.(?:kt|java)):([0-9]+)\)$"),
        native: rule(r"^(?:[0-9]+\s+)?([A-Za-z][A-Za-z0-9_.-]*)\s+0x[0-9a-f]+(?:\s+0x[0-9a-f]+)?\s*\+\s*([0-9]+)$"),
        web: rule(
            r"(?:^|[/(@])(main\.dart\.(?:js|mjs|wasm)|flutter_bootstrap\.js|canvaskit\.(?:js|wasm)):([0-9]+):([0-9]+)\)?$",
        ),
        ours: rule(r"^(?:package:(?:wordperch\w*|flutter|flutter_\w+)/|dart:)"),
    }
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame(Box<str>);

impl Frame {
    pub fn parse(line: &str) -> Option<Self> {
        let shapes = &*SHAPES;
        let line = line.trim();
        if line.len() > FRAME {
            return None;
        }
        let line = line
            .replace("<anonymous closure>", "closure")
            .replace("<fn>", "closure");
        let part = |found: &regex::Captures<'_>, at: usize| found.get(at).map_or("", |m| m.as_str()).to_owned();
        if let Some(found) = shapes.dart.captures(&line) {
            let (function, file, row, column) = (part(&found, 1), part(&found, 2), part(&found, 3), part(&found, 4));
            let place = [&*row, &*column]
                .iter()
                .filter(|p| !p.is_empty())
                .fold(String::new(), |all, p| all + ":" + p);
            let file = if file.split('/').all(identifier) {
                &*file
            } else {
                "package:other"
            };
            return Some(Self(if shapes.ours.is_match(file) && identifier(&function) {
                format!("{function} {file}{place}").into()
            } else {
                format!("{file}{place}").into()
            }));
        }
        if let Some(found) = shapes.java.captures(&line) {
            let (function, file, row) = (part(&found, 1), part(&found, 2), part(&found, 3));
            let named = identifier(&function) && identifier(&file);
            return named.then(|| Self(format!("{function} {file}:{row}").into()));
        }
        if let Some(found) = shapes.native.captures(&line) {
            let (binary, offset) = (part(&found, 1), part(&found, 2));
            return identifier(&binary).then(|| Self(format!("{binary} +{offset}").into()));
        }
        let found = shapes.web.captures(&line)?;
        let (file, row, column) = (part(&found, 1), part(&found, 2), part(&found, 3));
        Some(Self(format!("{file}:{row}:{column}").into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stack(Vec<Frame>);

impl Stack {
    pub fn parse(lines: &[String]) -> Self {
        Self(
            lines
                .iter()
                .take(FRAMES)
                .filter_map(|line| Frame::parse(line))
                .collect(),
        )
    }

    pub fn frames(&self) -> &[Frame] {
        &self.0
    }

    pub fn text(&self) -> String {
        let frames: Vec<&str> = self.0.iter().map(Frame::as_str).collect();
        frames.join("\n")
    }
}

#[derive(Debug, Clone)]
pub struct App {
    pub platform: Label,
    pub version: Name,
    pub system: Name,
    pub model: Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Error,
    Crash,
    Hang,
    MemoryStop,
}

#[derive(Debug, Clone)]
pub enum Happened {
    Trouble {
        what: Trouble,
        error: Name,
        stack: Stack,
        took: Option<Duration>,
    },
    Frames {
        shown: u32,
        slow: u32,
        frozen: u32,
        longest: Duration,
    },
    Request {
        route: Label,
        status: Option<u16>,
        took: Duration,
    },
    Started {
        took: Duration,
    },
    Opened {
        took: Duration,
    },
    Voice {
        connected: Option<Duration>,
        first_sound: Option<Duration>,
        dropouts: u32,
        route_changes: u32,
    },
}

#[derive(Debug, Clone)]
pub struct Reported {
    pub from: Reporter,
    pub app: App,
    pub at: i64,
    pub trace: Option<TraceId>,
    pub span: Option<SpanId>,
    pub screen: Option<Label>,
    pub happened: Happened,
}

impl Reported {
    fn filled(&self, record: Record) -> Record {
        let mut record = record
            .maybe("app.screen.name", self.screen)
            .with("os.name", self.app.platform)
            .with("os.version", self.app.system.clone())
            .with("device.model.identifier", self.app.model.clone())
            .with("app.version", self.app.version.clone());
        record.at = self.at;
        record.trace = self.trace;
        record.span = self.span;
        record.parent = None;
        record.reporter = Some(self.from.clone());
        match &self.happened {
            Happened::Trouble { error, stack, took, .. } => record
                .with("exception.type", error.clone())
                .maybe("exception.stacktrace", (!stack.0.is_empty()).then(|| stack.clone()))
                .maybe("wordperch.duration.ms", *took)
                .severity(Severity::Error),
            Happened::Frames {
                shown,
                slow,
                frozen,
                longest,
            } => record
                .with("wordperch.frames", *shown)
                .with("wordperch.frames.slow", *slow)
                .with("wordperch.frames.frozen", *frozen)
                .with("wordperch.frames.longest.ms", *longest)
                .severity(if *frozen > 0 { Severity::Warn } else { Severity::Info }),
            Happened::Request { route, status, took } => {
                let failed = status.is_none_or(|status| status >= 500);
                let mut record = record
                    .with("http.route", *route)
                    .maybe("http.response.status_code", *status)
                    .severity(if failed { Severity::Error } else { Severity::Warn });
                record.took = Some(*took);
                record
            }
            Happened::Started { took } | Happened::Opened { took } => {
                let mut record = record;
                record.took = Some(*took);
                record
            }
            Happened::Voice {
                connected,
                first_sound,
                dropouts,
                route_changes,
            } => record
                .maybe("wordperch.voice.connect.ms", *connected)
                .maybe("wordperch.voice.first_sound.ms", *first_sound)
                .with("wordperch.voice.dropouts", *dropouts)
                .with("wordperch.voice.route_changes", *route_changes)
                .severity(if *dropouts > 0 { Severity::Warn } else { Severity::Info }),
        }
    }

    const fn kind(&self) -> &'static str {
        match self.happened {
            Happened::Trouble { what, .. } => match what {
                Trouble::Error => "device_error",
                Trouble::Crash => "device_crash",
                Trouble::Hang => "device_hang",
                Trouble::MemoryStop => "device_memory",
            },
            Happened::Frames { .. } => "device_frames",
            Happened::Request { .. } => "device_request",
            Happened::Started { .. } => "device_start",
            Happened::Opened { .. } => "device_book",
            Happened::Voice { .. } => "device_voice",
        }
    }

    pub fn told(&self, development: &Development, text: &str) -> Record {
        self.filled(Record::development(development, self.kind()))
            .content(development, "exception.message", text)
    }
}

impl From<Reported> for Record {
    fn from(event: Reported) -> Self {
        event.filled(Record::everyday(event.kind()))
    }
}

#[derive(Debug)]
pub struct Did<'a> {
    pub development: &'a Development,
    pub from: Reporter,
    pub at: i64,
    pub trace: Option<TraceId>,
    pub span: Option<SpanId>,
    pub action: Label,
    pub screen: Option<Label>,
    pub target: Option<&'a str>,
    pub book: Option<&'a str>,
    pub text: Option<&'a str>,
}

impl From<Did<'_>> for Record {
    fn from(event: Did<'_>) -> Self {
        let development = event.development;
        let mut record = Record::development(development, "device_action")
            .with("wordperch.action", event.action)
            .maybe("app.screen.name", event.screen)
            .maybe("wordperch.target", event.target.map(Name::of))
            .maybe("wordperch.book", event.book.and_then(|book| Id::of(development, book)))
            .content(development, "message", event.text.unwrap_or_default());
        record.at = event.at;
        record.trace = event.trace;
        record.span = event.span;
        record.parent = None;
        record.reporter = Some(event.from);
        record
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stack_keeps_places_and_drops_everything_else() {
        for (line, kept) in [
            (
                "#0      _ReaderPageState._open.<anonymous closure> (package:wordperch_playground/reader/page.dart:120:9)",
                Some("_ReaderPageState._open.closure package:wordperch_playground/reader/page.dart:120:9"),
            ),
            (
                "#1      new Vault.secretName (package:someone_else/src/vault.dart:3)",
                Some("package:someone_else/src/vault.dart:3"),
            ),
            (
                "at org.wordperch.Host.onCreate(Host.kt:41)",
                Some("org.wordperch.Host.onCreate Host.kt:41"),
            ),
            (
                "3   Runner   0x0000000100a2c4d8 0x100a00000 + 181464",
                Some("Runner +181464"),
            ),
            (
                "    at Object.aB (https://home.test/reader/main.dart.js:4021:77)",
                Some("main.dart.js:4021:77"),
            ),
            ("Call me Ishmael. Some years ago", None),
            ("#0 Call me Ishmael (package:wordperch_playground/a.dart:1:1)", None),
            ("password=hunter2", None),
        ] {
            assert_eq!(Frame::parse(line).as_ref().map(Frame::as_str), kept, "{line}");
        }
        let hidden =
            Frame::parse("#0 q7Jx0aVb3TzNcW5rYpLm8sKdHf2GuEi4oXy6BnAQwZt (package:wordperch_playground/a.dart:1:1)");
        assert_eq!(hidden.unwrap().as_str(), "package:wordperch_playground/a.dart:1:1");
        let hidden =
            Frame::parse("#0 a (package:wordperch_playground/q7Jx0aVb3TzNcW5rYpLm8sKdHf2GuEi4oXy6BnAQwZt:1:1)");
        assert_eq!(hidden.unwrap().as_str(), "package:other:1:1");
    }

    #[test]
    fn an_error_is_named_by_its_type_only() {
        for (text, name) in [
            ("StateError", "StateError"),
            ("_TypeError", "_TypeError"),
            ("ApiFailure", "ApiFailure"),
            ("SIGSEGV", "SIGSEGV"),
            ("Bad state: Call me Ishmael Error", "other"),
            ("hunter2", "other"),
            ("q7Jx0aVb3TzNcW5rYpLm8sError", "other"),
        ] {
            assert_eq!(error_type(text).as_str(), name, "{text}");
        }
    }

    #[test]
    fn a_screen_is_one_of_ours_and_reading_tells_its_page_turns_apart() {
        for name in ["reader", "focus", "page_slide", "page_curl", "page_fade", "page_scroll"] {
            assert_eq!(screen(name).as_str(), name);
            assert_eq!(part_of_reader(name), name.starts_with("page_"), "{name}");
        }
        for text in ["Moby Dick", "page_", "page_flip", "Page_Curl"] {
            assert_eq!(screen(text).as_str(), "other", "{text}");
        }
    }
}

use wordperch_signals::event::SLOW;
use wordperch_signals::record::{Field, Record, Severity};
use wordperch_signals::{Label, device};

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Trouble {
    pub(crate) happened: bool,
    pub(crate) what: Option<String>,
    pub(crate) reason: Option<String>,
}

const WHAT: [&str; 7] = [
    "http.route",
    "wordperch.job",
    "wordperch.plugin",
    "wordperch.library.action",
    "gen_ai.tool.name",
    "gen_ai.operation.name",
    "exception.type",
];

const REASON: [&str; 3] = ["error.type", "http.response.status_code", "wordperch.outcome"];

const LIMITS: [&str; 4] = ["blank", "too_many_steps", "too_much_text", "out_of_time"];

fn plain(field: &Field) -> Option<String> {
    match field {
        Field::Label(label) => Some(label.as_str().to_owned()),
        Field::Name(name) => Some(name.as_str().to_owned()),
        Field::Number(number) => Some(number.to_string()),
        Field::Flag(_) | Field::Stack(_) | Field::Id(_) | Field::Content(_) => None,
    }
}

fn named(record: &Record, name: &str) -> Option<String> {
    let (_, field) = record.fields().iter().find(|(label, _)| label.as_str() == name)?;
    plain(field)
}

fn frames(record: &Record) -> bool {
    named(record, "wordperch.frames.slow").is_some_and(|slow| slow != "0")
}

fn counted_under_reader(record: &Record) -> bool {
    record.kind() == Label::new("device_frames")
        && named(record, "app.screen.name").is_some_and(|screen| device::part_of_reader(&screen))
}

fn limit(record: &Record) -> Option<String> {
    named(record, "wordperch.outcome").filter(|outcome| LIMITS.contains(&outcome.as_str()))
}

pub(crate) fn trouble(record: &Record) -> Trouble {
    if counted_under_reader(record) {
        return Trouble::default();
    }
    let refused = named(record, "wordperch.outcome").as_deref() == Some("refused");
    if refused && record.kind() == Label::new("agent_tool") {
        return Trouble::default();
    }
    let slow = record.took().is_some_and(|took| took >= SLOW);
    if limit(record).is_some() && named(record, "gen_ai.operation.name").as_deref() == Some("talk") {
        return Trouble::default();
    }
    let bad = matches!(record.shown_severity(), Severity::Warn | Severity::Error);
    if !(bad || frames(record) || (slow && record.kind() != Label::new("turn"))) {
        return Trouble::default();
    }
    let place = || {
        let file = named(record, "code.file.path")?;
        Some(format!("{file}:{}", named(record, "code.line.number")?))
    };
    Trouble {
        happened: true,
        what: WHAT.iter().find_map(|name| named(record, name)).or_else(place),
        reason: if bad {
            limit(record)
                .or_else(|| REASON.iter().find_map(|name| named(record, name)))
                .or_else(|| named(record, "message"))
        } else {
            Some("slow".to_owned())
        },
    }
}

fn place(route: &str) -> &'static str {
    let local = route.strip_prefix("/api/v2/").unwrap_or(route);
    let local = local.strip_prefix("display/").unwrap_or(local);
    let mut parts = local.trim_start_matches('/').split('/');
    let first = parts.next().unwrap_or_default();
    let area = if first == "me" {
        parts.next().unwrap_or("me")
    } else {
        first
    };
    match (area, parts.next()) {
        ("search", _) | ("notes", Some("search")) => "A search",
        ("home" | "up-next" | "showcase", _) => "Loading Home",
        ("books", None) | ("libraries" | "authors" | "series" | "lists" | "shelves" | "covers", _) => {
            "Loading the library"
        }
        ("books" | "editions" | "reading" | "loans", _) => "Loading a book",
        ("notes" | "note-drafts" | "notebook" | "highlights" | "bookmarks", _) => "Loading or saving a note",
        ("ai" | "intelligence" | "assistant" | "ask-history", _) => "An AI request",
        ("voice", _) => "Live voice",
        ("speech", _) => "Reading aloud",
        ("music", _) => "Music",
        ("auth" | "setup" | "pairings" | "agent-requests" | "sign-in" | "session", _) => "Signing in",
        ("admin", _) => "A page of Your server",
        ("reader", _) => "Loading the web reader",
        _ => "A request to your server",
    }
}

fn work(job: &str) -> &'static str {
    match job {
        "backup" => "A backup",
        "backup_copy" => "Copying a backup to your storage",
        "backup_fetch" => "Fetching a backup from your storage",
        "restore" => "Restoring a backup",
        "catalog_sync" => "Checking your library for changes",
        "prepare_book" => "Getting a book ready",
        "sign_in_provider" => "Checking the sign-in service",
        "home_edition" => "Preparing Home",
        "push" => "Sending notifications",
        "study_sweep" => "Tidying up study cards",
        "automations" => "Running automations",
        _ => "Work in the background",
    }
}

fn cause(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "disk_full" | "backup_no_space" | "restore_no_space" => "the disk is full",
        "backup_write_failed" | "restore_write_failed" => "the file couldn’t be written",
        "backup_check_failed" => "the file didn’t pass its check",
        "database_busy" => "the server was busy",
        "database_damaged" => "the database is damaged",
        "timed_out" => "it took too long",
        "connection_refused" | "connection_lost" | "name_not_found" | "unreachable" => "it couldn’t connect",
        "certificate_refused" => "the connection wasn’t secure",
        "permission_denied" => "it wasn’t allowed to",
        "unauthorized" => "the sign-in or key was refused",
        "rate_limited" => "it was asked for too often",
        "out_of_memory" => "memory ran out",
        "superseded" => "a newer one took over",
        "library_unavailable" => "your library didn’t answer",
        "storage_key_refused" => "the storage refused the key",
        "storage_full" => "the storage is full",
        "storage_busy" => "the storage was busy",
        "storage_unreachable" => "the storage didn’t answer",
        "storage_changed" => "what came back wasn’t what was sent",
        "storage_failed" => "the storage couldn’t do it",
        "copy_key_locked" => "the server couldn’t open its key",
        "copy_unreadable" => "the backup couldn’t be read",
        "copy_damaged" | "backup_damaged" => "the backup is damaged",
        "copy_newer" | "backup_newer" => "it was made by a newer WordPerch",
        "no_copies" => "no backups were found there",
        "restore_key_not_added" => "the server’s key file couldn’t be changed",
        "restore_backup_failed" => "what you have now couldn’t be backed up first",
        "backup_not_upgraded" => "it couldn’t be brought up to date",
        "restore_not_started" => "the server couldn’t start with it",
        "restore_interrupted" => "the server stopped in the middle",
        _ => return None,
    })
}

fn answer(severity: &str, reason: Option<&str>) -> &'static str {
    match reason {
        Some("blank") => "An AI answer came back empty",
        Some("too_many_steps") => "An AI answer stopped after looking up too much",
        Some("too_much_text") => "An AI answer stopped after reading too much",
        Some("out_of_time" | "slow") => "An AI answer took too long",
        _ if severity == "warn" => "An AI question wasn’t answered",
        _ => "An AI answer didn’t finish",
    }
}

fn device(kind: &str) -> &'static str {
    match kind {
        "device_crash" => "The app closed unexpectedly",
        "device_hang" => "The app stopped responding",
        "device_memory" => "The app closed because the device ran out of memory",
        "device_frames" => "Scrolling wasn’t smooth",
        "device_start" => "The app took too long to start",
        "device_book" => "Opening a book took too long",
        "device_voice" => "Live voice cut out",
        _ => "Something went wrong in the app",
    }
}

pub(crate) fn told((kind, severity): (&str, &str), what: Option<&str>, reason: Option<&str>) -> String {
    let slow = reason == Some("slow");
    let ended = |who: &str, failed: &str| {
        if slow {
            return format!("{who} took too long");
        }
        match reason.and_then(cause) {
            Some(cause) => format!("{who} {failed}: {cause}"),
            None => format!("{who} {failed}"),
        }
    };
    let what = what.unwrap_or_default();
    match kind {
        "request" | "device_request" => ended(place(what), "didn’t work"),
        "job" => ended(work(what), "didn’t finish"),
        "plugin" => ended("A plugin", "didn’t work"),
        "library" => ended("Your library", "didn’t answer"),
        "turn" => answer(severity, reason).to_owned(),
        "tool" => ended("A step of an AI answer", "didn’t work"),
        "agent_tool" => ended("A request from a connected agent", "didn’t work"),
        "panic" => "Your server ran into a fault".to_owned(),
        "log" => ended("Something on your server", "went wrong"),
        kind if kind.starts_with("device_") => device(kind).to_owned(),
        _ => "Something went wrong".to_owned(),
    }
}

pub(crate) fn step(kind: &str) -> &'static str {
    match kind {
        "started" => "Your server started",
        "device_start" => "The app started",
        "device_book" => "A book was opened",
        "device_frames" => "The app was in use",
        "device_voice" => "Live voice was used",
        "turn" => "AI answered a question",
        "agent_tool" => "A connected agent asked for something",
        _ => "Your server did some work",
    }
}

pub(crate) fn system(name: String) -> String {
    match name.as_str() {
        "ios" => "iOS".to_owned(),
        "android" => "Android".to_owned(),
        "web" => "Browser".to_owned(),
        _ => name,
    }
}

pub(crate) fn code(parts: &[Option<&str>]) -> String {
    let parts: Vec<&str> = parts.iter().flatten().copied().collect();
    parts.join(" · ")
}

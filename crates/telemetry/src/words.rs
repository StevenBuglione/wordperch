use wordperch_signals::Label;
use wordperch_signals::event::SLOW;
use wordperch_signals::record::{Field, Record, Severity};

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

fn limit(record: &Record) -> Option<String> {
    named(record, "wordperch.outcome").filter(|outcome| LIMITS.contains(&outcome.as_str()))
}

pub(crate) fn trouble(record: &Record) -> Trouble {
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

fn answer(severity: &str, reason: Option<&str>) -> Option<String> {
    Some(match reason? {
        "blank" => "An AI model sent back a blank answer.".to_owned(),
        "too_many_steps" => "An AI answer ended because it looked things up too many times.".to_owned(),
        "too_much_text" => "An AI answer ended because it read too much text.".to_owned(),
        "out_of_time" => "An AI answer ended because it took too long.".to_owned(),
        reason if severity == "warn" => format!("An AI question was refused ({}).", reason.replace('_', " ")),
        _ => return None,
    })
}

pub(crate) fn told((kind, severity): (&str, &str), what: Option<&str>, reason: Option<&str>) -> String {
    let what = what.unwrap_or("something");
    let slow = reason == Some("slow");
    let because = |text: String| match reason {
        Some(reason) => format!("{text} ({}).", reason.replace('_', " ")),
        None => format!("{text}."),
    };
    match kind {
        "request" if slow => format!("The server took more than two seconds to answer {what}."),
        "request" => because(format!("The server couldn't answer {what}")),
        "job" if slow => format!("The {what} job took a long time."),
        "job" => because(format!("The {what} job failed")),
        "plugin" if slow => format!("The plugin {what} was slow."),
        "plugin" => because(format!("The plugin {what} failed")),
        "library" if slow => format!("Your library was slow to answer ({what})."),
        "library" => because(format!("Your library didn't answer ({what})")),
        "turn" => answer(severity, reason).unwrap_or_else(|| because("An AI answer failed".to_owned())),
        "tool" if slow => format!("The AI's {what} step was slow."),
        "tool" => because(format!("The AI's {what} step failed")),
        "panic" => format!("The server hit a fault at {what}."),
        "log" => because(format!("The server logged a warning at {what}")),
        "device_error" => format!("The app hit an error ({what})."),
        "device_crash" => format!("The app crashed ({what})."),
        "device_hang" => "The app stopped responding.".to_owned(),
        "device_memory" => "The device closed the app because it ran out of memory.".to_owned(),
        "device_frames" => "Scrolling or an animation wasn't smooth.".to_owned(),
        "device_request" if slow => format!("The app waited a long time for {what}."),
        "device_request" => because(format!("The app couldn't reach {what}")),
        "device_start" => "The app was slow to start.".to_owned(),
        "device_book" => "A book was slow to open.".to_owned(),
        "device_voice" => "Live voice cut out.".to_owned(),
        _ => because(format!("Something went wrong ({what})")),
    }
}

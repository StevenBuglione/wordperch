use serde_json::Value as Json;
use wordperch_creations_api::Creations;
use wordperch_creations_api::run::Language;
use wordperch_helpers_api::Chosen;

use crate::schedule;

const NOON: i64 = 12 * 3_600;
const EVENING: i64 = 18 * 3_600;

const ENGLISH_PICKS: [&str; 8] = [
    "Daily pick",
    "Monday pick",
    "Tuesday pick",
    "Wednesday pick",
    "Thursday pick",
    "Friday pick",
    "Saturday pick",
    "Sunday pick",
];

const SPANISH_PICKS: [&str; 8] = [
    "Libro del día",
    "Libro del lunes",
    "Libro del martes",
    "Libro del miércoles",
    "Libro del jueves",
    "Libro del viernes",
    "Libro del sábado",
    "Libro del domingo",
];

const ENGLISH_LINES: [&str; 3] = ["A line for the morning", "A line for the day", "A line for the evening"];

const SPANISH_LINES: [&str; 3] = [
    "Una frase para la mañana",
    "Una frase para el día",
    "Una frase para la noche",
];

struct Names {
    english: &'static [&'static str],
    spanish: &'static [&'static str],
    fitting: fn(&schedule::Timed) -> usize,
}

fn by_day(timed: &schedule::Timed) -> usize {
    timed.weekday.and_then(|day| usize::try_from(day).ok()).unwrap_or(0)
}

const fn by_hour(timed: &schedule::Timed) -> usize {
    match timed.seconds {
        ..NOON => 0,
        NOON..EVENING => 1,
        _ => 2,
    }
}

const PICKS: Names = Names {
    english: &ENGLISH_PICKS,
    spanish: &SPANISH_PICKS,
    fitting: by_day,
};

const LINES: Names = Names {
    english: &ENGLISH_LINES,
    spanish: &SPANISH_LINES,
    fitting: by_hour,
};

pub(crate) fn named<C: Creations>(example: &str, file: &str, chosen: &Chosen, language: Language) -> Option<String> {
    let names = match example {
        "sunday-pick" => PICKS,
        "morning-line" => LINES,
        _ => return None,
    };
    let creation = C::read(file).ok()?;
    let ours = |name: &str| names.english.contains(&name) || names.spanish.contains(&name);
    if !ours(&creation.name) {
        return None;
    }
    let all = match language {
        Language::English => names.english,
        Language::Spanish => names.spanish,
    };
    let name = *all.get((names.fitting)(schedule::times(&creation, chosen).first()?))?;
    if name == creation.name {
        return None;
    }
    let mut json: Json = serde_json::from_str(file).ok()?;
    *json.get_mut("name")? = Json::String(name.to_owned());
    Some(json.to_string())
}

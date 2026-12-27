use std::collections::BTreeMap;

use serde_json::{Value as Json, json};
use wordperch_creations_api::Problem;
use wordperch_creations_api::format::{Choice, ChoiceKind, Creation};
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::{Language, Pickable, Turn, Turns};

use super::phrase::{Phrase, Title, Tongue};
use super::tongue;
use crate::read::{self, DAYS, LINES};

const EVERY_DAY: &str = "every-day";
const COUNTS: [i64; 8] = [1, 2, 3, 4, 5, 6, 8, 12];
const LENGTHS: [i64; 7] = [30, 60, 120, 180, 300, 480, 600];
const PERCENTS: [i64; 6] = [50, 60, 70, 75, 80, 90];
const AGES: [i64; 6] = [1, 7, 30, 90, 180, 365];
const TESTS: [&str; 4] = ["is", "is-not", "at-least", "at-most"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Word {
    Day,
    Clock,
    Picked,
    Seen,
    Length,
    Percent,
    Ago,
}

fn step<'a>(json: &'a mut Json, name: &str) -> Option<&'a mut Json> {
    match json {
        Json::Object(map) => map.get_mut(name),
        Json::Array(items) => {
            let named = |item: &Json| [item.get("id"), item.get("as")].contains(&Some(&Json::from(name)));
            let at = items
                .iter()
                .position(named)
                .or_else(|| name.parse().ok().filter(|at| *at < items.len()))?;
            items.get_mut(at)
        }
        Json::Null | Json::Bool(_) | Json::Number(_) | Json::String(_) => None,
    }
}

fn walked<'a>(file: &'a mut Json, place: &str) -> Option<&'a mut Json> {
    place.split('.').try_fold(file, step)
}

fn tested(test: &mut Json) -> Option<(Word, &mut Json)> {
    let field = test.get("field")?.as_str()?.to_owned();
    let map = test.as_object_mut()?;
    let how = TESTS.into_iter().find(|how| map.contains_key(*how))?;
    let value = map.get_mut(how)?;
    if value.is_object() {
        return value.get_mut("days-from-today").map(|days| (Word::Ago, days));
    }
    let word = match field.as_str() {
        "minutes" => Word::Length,
        "percent" => Word::Percent,
        _ => return None,
    };
    Some((word, value))
}

fn found<'a>(file: &'a mut Json, place: &str) -> Option<(Word, &'a mut Json)> {
    let (inside, last) = place.rsplit_once('.')?;
    if last == "day" {
        return walked(file, inside).map(|time| (Word::Day, time));
    }
    let (_, parent) = inside.rsplit_once('.')?;
    let json = walked(file, place)?;
    match (parent, last) {
        ("where", _) => tested(json),
        (_, "at") => Some((Word::Clock, json)),
        (_, "count") => Some((Word::Picked, json)),
        (_, "most") => Some((Word::Seen, json)),
        _ => None,
    }
}

fn now(word: Word, json: &Json) -> Option<String> {
    Some(match word {
        Word::Day => {
            let day = json.get("day").and_then(Json::as_str);
            day.unwrap_or(EVERY_DAY).to_owned()
        }
        Word::Clock => json.as_str()?.to_owned(),
        Word::Ago => json.as_i64()?.unsigned_abs().to_string(),
        Word::Picked | Word::Seen | Word::Length | Word::Percent => json.as_i64()?.to_string(),
    })
}

fn numbers(numbers: &[i64], now: &str, words: impl Fn(i64) -> String) -> Vec<Pickable> {
    let mut all = numbers.to_vec();
    if let Ok(now) = now.parse()
        && !all.contains(&now)
    {
        all.push(now);
        all.sort_unstable();
    }
    let pickable = |number: i64| Pickable {
        value: number.to_string(),
        words: words(number),
    };
    all.into_iter().map(pickable).collect()
}

fn days(tongue: &dyn Tongue, every: bool) -> Vec<Pickable> {
    let every = every.then(|| Pickable {
        value: EVERY_DAY.to_owned(),
        words: tongue.title(Title::EachDay).to_owned(),
    });
    let named = DAYS.into_iter().map(|day| Pickable {
        value: day.to_owned(),
        words: tongue.weekday(day),
    });
    every.into_iter().chain(named).collect()
}

fn of_choice(choice: &Choice, chosen: &BTreeMap<String, Value>, tongue: &dyn Tongue) -> Turn {
    let now = match chosen.get(&choice.id) {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Text(text) | Value::Book(text)) => text.clone(),
        Some(Value::Day(_) | Value::YesNo(_)) | None => String::new(),
    };
    let within = |number: &i64| {
        choice.least.is_none_or(|least| *number >= least) && choice.most.is_none_or(|most| *number <= most)
    };
    let allowed = |all: &[i64]| all.iter().copied().filter(within).collect::<Vec<i64>>();
    let turns = match choice.kind {
        ChoiceKind::Minutes => Turns::One(numbers(&allowed(&LENGTHS), &now, |minutes| tongue.minutes(minutes))),
        ChoiceKind::Number => Turns::One(numbers(&allowed(&COUNTS), &now, |count| tongue.few(count, None))),
        ChoiceKind::Lines => Turns::One(numbers(&LINES, &now, |count| tongue.lines(count).to_owned())),
        ChoiceKind::Weekday => Turns::One(days(tongue, false)),
        ChoiceKind::Book
        | ChoiceKind::Shelf
        | ChoiceKind::Collection
        | ChoiceKind::OwnCollection
        | ChoiceKind::Connection => Turns::Own(choice.kind),
    };
    Turn {
        title: choice.label.clone(),
        now,
        optional: choice.optional,
        turns,
    }
}

fn of_word(word: Word, now: String, tongue: &dyn Tongue) -> Turn {
    let few = |count| tongue.few(count, None);
    let (title, turns) = match word {
        Word::Day => (Title::Day, Turns::One(days(tongue, true))),
        Word::Clock => (Title::Clock, Turns::Clock),
        Word::Picked => (Title::Count, Turns::One(numbers(&COUNTS, &now, few))),
        Word::Seen => (Title::Most, Turns::One(numbers(&COUNTS, &now, few))),
        Word::Length => {
            let options = numbers(&LENGTHS, &now, |minutes| tongue.minutes(minutes));
            (Title::Length, Turns::One(options))
        }
        Word::Percent => {
            let options = numbers(&PERCENTS, &now, |percent| format!("{percent}%"));
            (Title::Percent, Turns::One(options))
        }
        Word::Ago => {
            let options = numbers(&AGES, &now, |days| tongue.days(days.unsigned_abs(), false));
            (Title::Days, Turns::One(options))
        }
    };
    Turn {
        title: tongue.title(title).to_owned(),
        now,
        optional: false,
        turns,
    }
}

pub(crate) fn turn_of(file: &str, chosen: &BTreeMap<String, Value>, place: &str, language: Language) -> Option<Turn> {
    let tongue = tongue(language);
    if let Some(id) = place.strip_prefix("choices.") {
        let creation = read::read(file).ok()?;
        return creation.choice(id).map(|choice| of_choice(choice, chosen, tongue));
    }
    let mut json: Json = serde_json::from_str(file).ok()?;
    let (word, json) = found(&mut json, place)?;
    now(word, json).map(|now| of_word(word, now, tongue))
}

fn choose(choice: &Choice, chosen: &mut BTreeMap<String, Value>, value: &str) -> Option<()> {
    if value.is_empty() {
        chosen.remove(&choice.id);
        return choice.optional.then_some(());
    }
    let value = match choice.kind {
        ChoiceKind::Minutes | ChoiceKind::Number => {
            let number: i64 = value.parse().ok()?;
            let fits = number >= choice.least.unwrap_or(1) && number <= choice.most.unwrap_or(10_000);
            fits.then_some(Value::Number(number))?
        }
        ChoiceKind::Lines => {
            let lines = value.parse().ok().filter(|lines| LINES.contains(lines));
            Value::Number(lines?)
        }
        ChoiceKind::Weekday => DAYS.contains(&value).then(|| Value::Text(value.to_owned()))?,
        ChoiceKind::Book => Value::Book(value.to_owned()),
        ChoiceKind::Shelf | ChoiceKind::Collection | ChoiceKind::OwnCollection | ChoiceKind::Connection => {
            Value::Text(value.to_owned())
        }
    };
    chosen.insert(choice.id.clone(), value);
    Some(())
}

fn within(value: &str, most: i64) -> Option<i64> {
    value.parse().ok().filter(|number| (1..=most).contains(number))
}

fn write(word: Word, json: &mut Json, value: &str) -> Option<()> {
    *json = match word {
        Word::Day => return write_day(json, value),
        Word::Clock => json!(value),
        Word::Ago => json!(-within(value, 3_650)?),
        Word::Percent => json!(within(value, 100)?),
        Word::Picked | Word::Seen => json!(within(value, 60)?),
        Word::Length => json!(within(value, 6_000)?),
    };
    Some(())
}

fn write_day(json: &mut Json, value: &str) -> Option<()> {
    let time = json.as_object_mut()?;
    if value == EVERY_DAY {
        time.remove("day");
        time.insert("every".to_owned(), json!("day"));
    } else {
        time.insert("day".to_owned(), json!(value));
        time.insert("every".to_owned(), json!("week"));
    }
    Some(())
}

pub(crate) fn turned(
    file: &str,
    chosen: &mut BTreeMap<String, Value>,
    place: &str,
    value: &str,
) -> Result<String, Problem> {
    let refused = || Problem {
        at: place.to_owned(),
        says: "This word can't be changed to that.".to_owned(),
    };
    if let Some(id) = place.strip_prefix("choices.") {
        let creation = read::read(file).map_err(|_| refused())?;
        let choice = creation.choice(id).ok_or_else(refused)?;
        choose(choice, chosen, value).ok_or_else(refused)?;
        return Ok(file.to_owned());
    }
    let mut json: Json = serde_json::from_str(file).map_err(|_| refused())?;
    let (word, found) = found(&mut json, place).ok_or_else(refused)?;
    write(word, found, value).ok_or_else(refused)?;
    let file = json.to_string();
    read::read(&file).map_err(|_| refused())?;
    Ok(file)
}

pub(crate) fn chosen_words(
    creation: &Creation,
    chosen: &BTreeMap<String, Value>,
    lost: &[String],
    language: Language,
) -> BTreeMap<String, String> {
    let tongue = tongue(language);
    let words = creation.choices.iter().filter_map(|choice| {
        if lost.contains(&choice.id) && chosen.contains_key(&choice.id) {
            let now = tongue.phrase(Phrase::WhichNow).replace("{}", &choice.label);
            return Some((choice.id.clone(), now));
        }
        let words = match (chosen.get(&choice.id)?, choice.kind) {
            (Value::Number(minutes), ChoiceKind::Minutes) => tongue.minutes(*minutes),
            (Value::Number(lines), ChoiceKind::Lines) => tongue.lines(*lines).to_owned(),
            (Value::Number(number), _) => tongue.few(*number, None),
            (Value::Text(day), ChoiceKind::Weekday) => tongue.weekday(day),
            (Value::Text(_) | Value::Book(_) | Value::Day(_) | Value::YesNo(_), _) => return None,
        };
        Some((choice.id.clone(), words))
    });
    words.collect()
}

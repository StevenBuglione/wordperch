use wordperch_creations_api::format::Point;
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::Language;

use crate::plain::tongue;

pub(crate) fn raw(value: &Value) -> String {
    match value {
        Value::Text(text) | Value::Book(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Day(day) => day.to_string(),
        Value::YesNo(yes) => yes.to_string(),
    }
}

fn is_length(point: &Point) -> bool {
    let (Point::Row(field) | Point::Event(field)) = point else {
        return false;
    };
    field.rsplit('.').next() == Some("minutes")
}

pub(crate) fn said(point: &Point, value: &Value, today: i64, language: Language) -> String {
    let tongue = tongue(language);
    match value {
        Value::Number(minutes) if is_length(point) => tongue.roughly(*minutes),
        Value::Day(day) => tongue.date(*day, today),
        Value::YesNo(yes) => tongue.yes_no(*yes).to_owned(),
        Value::Text(_) | Value::Book(_) | Value::Number(_) => raw(value),
    }
}

use std::ops::RangeInclusive;

use serde_json::Value;
use wordperch_library_api::own_details::EDITABLE;

use super::catalogue::{Numbered, Row, Writer};
use crate::catalog::sync::release_year;
use crate::catalog::text::plain_text;

const LONGEST_LINE: usize = 512;
const LONGEST_TEXT: usize = 32_768;
const MOST_WRITERS: usize = 16;
const NUMBERS: RangeInclusive<f64> = 0.0..=100_000.0;

fn line(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty() && text.len() <= LONGEST_LINE && !text.chars().any(char::is_control))
        .map(str::to_owned)
}

pub(super) fn accepted(field: &str, value: &Value) -> Option<Value> {
    if value.is_null() {
        return (EDITABLE.contains(&field) && field != "title").then_some(Value::Null);
    }
    match field {
        "title" | "language" | "series" => line(value).map(Value::from),
        "number" => value
            .as_f64()
            .filter(|number| NUMBERS.contains(number))
            .map(Value::from),
        "authors" => {
            let names = value.as_array().filter(|names| names.len() <= MOST_WRITERS)?;
            let mut kept: Vec<String> = Vec::new();
            for name in names {
                let name = line(name)?;
                if !kept.contains(&name) {
                    kept.push(name);
                }
            }
            (!kept.is_empty()).then(|| Value::from(kept))
        }
        "description" => {
            let text = plain_text(value.as_str().filter(|text| text.len() <= LONGEST_TEXT)?);
            (!text.is_empty()).then(|| Value::from(text))
        }
        "date" => release_year(Some(&line(value)?)).map(|year| Value::from(year.to_string())),
        _ => None,
    }
}

pub(super) fn told(row: &Row, field: &str) -> Value {
    let text = |value: &Option<String>| value.clone().map_or(Value::Null, Value::from);
    match field {
        "title" => Value::from(row.title.clone()),
        "authors" if !row.writers.is_empty() => row.writers.iter().map(|writer| writer.name.clone()).collect(),
        "description" => text(&row.summary),
        "date" => row.year.map_or(Value::Null, |year| Value::from(year.to_string())),
        "language" => text(&row.language),
        "number" if row.only.is_none() => row
            .place
            .and_then(|place| place.number)
            .map_or(Value::Null, Value::from),
        _ => Value::Null,
    }
}

pub(super) fn apply(row: &mut Row, field: &str, value: &Value) {
    let text = value.as_str().map(str::to_owned);
    match field {
        "title" => row.title = text.unwrap_or_default(),
        "description" => row.summary = text,
        "date" => row.year = release_year(text.as_deref()),
        "language" => row.language = text,
        "number" => {
            row.place = Some(Numbered { number: value.as_f64() });
        }
        "authors" => {
            let names = value.as_array().into_iter().flatten().filter_map(Value::as_str);
            row.writers = names
                .map(|name| Writer {
                    id: String::new(),
                    name: name.to_owned(),
                })
                .collect();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_what_can_be_shown_is_accepted() {
        for (field, sent, kept) in [
            ("title", json!("  The Lamp Road "), json!("The Lamp Road")),
            (
                "authors",
                json!(["Mara Quill", " Mara Quill", "Tom Reed"]),
                json!(["Mara Quill", "Tom Reed"]),
            ),
            ("authors", Value::Null, Value::Null),
            (
                "description",
                json!("<p>A lamp &amp; a road.</p>"),
                json!("A lamp & a road."),
            ),
            ("date", json!("1999-04-02"), json!("1999")),
            ("language", json!("en"), json!("en")),
            ("series", json!(" The River Gate "), json!("The River Gate")),
            ("series", Value::Null, Value::Null),
            ("number", json!(3), json!(3.0)),
            ("number", json!(2.5), json!(2.5)),
            ("number", Value::Null, Value::Null),
        ] {
            assert_eq!(accepted(field, &sent), Some(kept), "{field}: {sent}");
        }
        for (field, sent) in [
            ("title", Value::Null),
            ("title", json!(" ")),
            ("title", json!("a\nb")),
            ("title", json!(7)),
            ("authors", json!([])),
            ("authors", json!(["Mara Quill", ""])),
            ("authors", json!("Mara Quill")),
            ("description", json!("<br>")),
            ("date", json!("last spring")),
            ("series", json!(" ")),
            ("series", json!(3)),
            ("number", json!("3")),
            ("number", json!(-1)),
            ("number", json!(100_001)),
            ("publisher", json!("Lamp Press")),
        ] {
            assert_eq!(accepted(field, &sent), None, "{field}: {sent}");
        }
    }
}

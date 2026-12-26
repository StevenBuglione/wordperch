use serde_json::{Map, Value as Json, json};
use wordperch_creations_api::library::{Reached, Row, Value};
use wordperch_helpers_api::Chosen;

fn write(value: &Value) -> Json {
    match value {
        Value::Text(text) => json!({ "text": text }),
        Value::Number(number) => json!({ "number": number }),
        Value::Day(day) => json!({ "day": day }),
        Value::YesNo(yes) => json!({ "yes": yes }),
        Value::Book(book) => json!({ "book": book }),
    }
}

fn read(json: &Json) -> Option<Value> {
    let (kind, value) = json.as_object()?.iter().next()?;
    Some(match kind.as_str() {
        "text" => Value::Text(value.as_str()?.to_owned()),
        "number" => Value::Number(value.as_i64()?),
        "day" => Value::Day(value.as_i64()?),
        "yes" => Value::YesNo(value.as_bool()?),
        "book" => Value::Book(value.as_str()?.to_owned()),
        _ => return None,
    })
}

fn values<'a>(all: impl IntoIterator<Item = (&'a String, &'a Value)>) -> Json {
    let all = all.into_iter().map(|(name, value)| (name.clone(), write(value)));
    Json::Object(all.collect::<Map<String, Json>>())
}

fn read_values<T: FromIterator<(String, Value)>>(json: &Json) -> Option<T> {
    let all = json.as_object()?.iter();
    all.map(|(name, value)| Some((name.clone(), read(value)?))).collect()
}

pub(crate) fn chosen(chosen: &Chosen) -> String {
    values(chosen).to_string()
}

pub(crate) fn read_chosen(text: &str) -> Option<Chosen> {
    read_values(&serde_json::from_str(text).ok()?)
}

pub(crate) fn row(row: &Row) -> String {
    let reached = row.reached.iter().map(|place| json!([place.book, place.at]));
    json!({ "values": values(&row.values), "reached": reached.collect::<Vec<Json>>() }).to_string()
}

fn read_reached(json: &Json) -> Option<Reached> {
    let pair = json.as_array()?;
    Some(Reached {
        book: pair.first()?.as_str()?.to_owned(),
        at: u32::try_from(pair.get(1)?.as_u64()?).ok()?,
    })
}

pub(crate) fn read_row(text: &str) -> Option<Row> {
    let json: Json = serde_json::from_str(text).ok()?;
    let reached = json.get("reached")?.as_array()?.iter().map(read_reached);
    Some(Row {
        values: read_values(json.get("values")?)?,
        reached: reached.collect::<Option<Vec<Reached>>>()?,
    })
}

pub(crate) fn book(row: &Row) -> Option<&str> {
    let named = row.values.values().find_map(|value| match value {
        Value::Book(book) => Some(book.as_str()),
        Value::Text(_) | Value::Number(_) | Value::Day(_) | Value::YesNo(_) => None,
    });
    named.or_else(|| row.reached.first().map(|place| place.book.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_comes_back_as_it_was() {
        let all = [
            ("book", Value::Book("b1".to_owned())),
            ("day", Value::Day(20_000)),
            ("line", Value::Text("\"Quoted\" {row.x}".to_owned())),
            ("times", Value::Number(-3)),
            ("done", Value::YesNo(true)),
        ];
        let kept = Row {
            values: all.into_iter().map(|(name, value)| (name.to_owned(), value)).collect(),
            reached: vec![Reached {
                book: "b2".to_owned(),
                at: 7,
            }],
        };
        assert_eq!(read_row(&row(&kept)), Some(kept.clone()));
        assert_eq!(book(&kept), Some("b1"));
        assert_eq!(read_row("{}"), None);
        assert_eq!(read_row(r#"{"values":{"a":{"other":1}},"reached":[]}"#), None);
        assert_eq!(read_chosen("[]"), None);
    }
}

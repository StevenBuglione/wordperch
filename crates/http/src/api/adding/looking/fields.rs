use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordperch_contract::types as t;
use wordperch_folders_api::Identifier;
use wordperch_folders_api::adding::LookedUp;
use wordperch_sources_api::books::{BookFinding, Offered};
use wordperch_sources_api::records::{BookRecord, Contributor, Fact, FactValue, Level};

const AUTHOR: &str = "author";
const OWN: [&str; 13] = [
    "title",
    "subtitle",
    "authors",
    "series",
    "number",
    "description",
    "date",
    "language",
    "publisher",
    "firstPublished",
    "pages",
    "subjects",
    "cover",
];

fn authors(record: &BookRecord) -> Vec<String> {
    let wrote = |one: &&Contributor| {
        let role = one.role.as_deref();
        role.is_none_or(|role| role.eq_ignore_ascii_case(AUTHOR)) && !one.name.trim().is_empty()
    };
    let mut names: Vec<String> = Vec::new();
    for author in record.authors.iter().filter(wrote) {
        if !names.contains(&author.name) {
            names.push(author.name.clone());
        }
    }
    names
}

fn number(text: Option<&str>) -> Option<f64> {
    text?.trim().parse().ok().filter(|number: &f64| number.is_finite())
}

fn fact(fact: &Fact) -> Option<(String, Value)> {
    let label = fact.label.trim();
    if label.is_empty() || label.contains(':') || OWN.iter().any(|own| own.eq_ignore_ascii_case(label)) {
        return None;
    }
    let mut values: Vec<Value> = fact
        .values
        .iter()
        .map(|value| match value {
            FactValue::Text(text) | FactValue::Date(text) | FactValue::Link(text) => json!(text),
            FactValue::Number(number) => json!(number),
        })
        .collect();
    let value = match values.len() {
        0 => return None,
        1 => values.remove(0),
        _ => Value::Array(values),
    };
    Some((label.to_owned(), value))
}

fn fields(record: &BookRecord) -> BTreeMap<String, Value> {
    let text = |text: Option<&String>| text.filter(|text| !text.trim().is_empty()).map(|text| json!(text));
    let list = |list: &[String]| (!list.is_empty()).then(|| json!(list));
    let place = record.series.first();
    let mut fields: BTreeMap<String, Value> = record.facts.iter().filter_map(fact).collect();
    let own = [
        ("title", text(record.title.as_ref())),
        ("subtitle", text(record.subtitle.as_ref())),
        ("authors", list(&authors(record))),
        ("series", text(place.map(|place| &place.name))),
        (
            "number",
            number(place.and_then(|place| place.number.as_deref())).map(Value::from),
        ),
        ("description", text(record.description.as_ref().map(|one| &one.text))),
        ("date", text(record.published.as_ref())),
        ("language", text(record.language.as_ref())),
        ("publisher", text(record.publisher.as_ref())),
        ("firstPublished", record.first_published.map(Value::from)),
        ("pages", record.pages.map(Value::from)),
        ("subjects", list(&record.subjects)),
    ];
    fields.extend(
        own.into_iter()
            .filter_map(|(field, value)| Some((field.to_owned(), value?))),
    );
    fields
}

pub(super) fn written(finding: BookFinding) -> LookedUp {
    let BookFinding {
        source,
        version,
        record,
    } = finding;
    let numbers = |level: Level| {
        let numbers = record.identifiers.iter().filter(move |one| one.level == level);
        numbers
            .map(|one| Identifier {
                kind: one.kind.clone(),
                value: one.value.clone(),
            })
            .collect()
    };
    LookedUp {
        source,
        version,
        fields: fields(&record),
        identifiers: numbers(Level::Edition),
        works: numbers(Level::Work),
        link: record.link.clone(),
        reference: record.id,
    }
}

pub(super) fn candidate(offered: Offered) -> t::AddedBookCandidate {
    let record = offered.record;
    let place = record.series.first();
    t::AddedBookCandidate {
        id: offered.id,
        authors: authors(&record),
        books: None,
        number: number(place.and_then(|place| place.number.as_deref())),
        cover: None,
        library: None,
        source: Some(offered.name),
        published: record
            .published
            .clone()
            .or_else(|| record.first_published.map(|year| year.to_string())),
        why: Vec::new(),
        name: match (record.title, record.subtitle) {
            (Some(title), Some(subtitle)) => format!("{title}: {subtitle}"),
            (Some(title), None) => title,
            (None, _) => record.id,
        },
    }
}

#[cfg(test)]
mod tests {
    use wordperch_sources_api::records::SeriesPlace;

    use super::*;

    #[test]
    fn a_source_can_bring_a_field_nobody_knew_but_never_dress_one_up_as_another() {
        let told = |label: &str, values: Vec<FactValue>| Fact {
            label: label.to_owned(),
            values,
        };
        let record = BookRecord {
            series: vec![SeriesPlace {
                name: "The River Gate".to_owned(),
                number: Some("2.5".to_owned()),
                ..SeriesPlace::default()
            }],
            authors: vec![
                Contributor {
                    name: "Mara Ellison".to_owned(),
                    ..Contributor::default()
                },
                Contributor {
                    name: "Otto Brandt".to_owned(),
                    role: Some("translator".to_owned()),
                    ..Contributor::default()
                },
            ],
            facts: vec![
                told(
                    "Narrators",
                    vec![FactValue::Text("Ann".to_owned()), FactValue::Text("Bo".to_owned())],
                ),
                told("Hours", vec![FactValue::Number(9.5)]),
                told("Title", vec![FactValue::Text("Another".to_owned())]),
                told("file:cover", vec![FactValue::Text("x".to_owned())]),
                told("Empty", Vec::new()),
            ],
            ..BookRecord::default()
        };
        assert_eq!(
            json!(fields(&record)),
            json!({
                "Hours": 9.5, "Narrators": ["Ann", "Bo"], "authors": ["Mara Ellison"],
                "number": 2.5, "series": "The River Gate",
            })
        );
    }
}

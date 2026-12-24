use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use wordperch_folders_api::adding::{Details, Field, Identified, Source};
use wordperch_folders_api::{Identifier, Metadata};

pub(super) const COVER: &str = "file:cover";
pub(super) const WORDS: &str = "file:words";
const FIRST: [&str; 8] = [
    "title",
    "authors",
    "series",
    "number",
    "description",
    "date",
    "language",
    "publisher",
];

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Edited {
    pub(super) value: Value,
    pub(super) by: Option<String>,
}

pub(super) type Edits = BTreeMap<String, Edited>;

#[derive(Debug, Clone)]
pub(super) struct Record {
    pub(super) source: Source,
    pub(super) fields: BTreeMap<String, Value>,
    pub(super) identifiers: Vec<Identifier>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Resolved {
    pub(super) details: Details,
    pub(super) metadata: Metadata,
}

fn best(field: &str, records: &[Record], edits: &Edits) -> Option<Field> {
    let edited = edits
        .get(field)
        .map(|edited| (&edited.value, Source::Person(edited.by.clone())));
    let (value, source) = edited.or_else(|| {
        records
            .iter()
            .find_map(|record| Some((record.fields.get(field)?, record.source.clone())))
    })?;
    Some(Field {
        field: field.to_owned(),
        value: value.clone(),
        source,
    })
}

fn named(records: &[Record], edits: &Edits) -> Vec<String> {
    let others = records
        .iter()
        .flat_map(|record| record.fields.keys())
        .chain(edits.keys())
        .filter(|field| !FIRST.contains(&field.as_str()) && !field.contains(':'))
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut fields = FIRST.map(str::to_owned).to_vec();
    fields.extend(others);
    fields
}

pub(super) fn resolve(records: &[Record], edits: &Edits) -> Resolved {
    let mut fields = named(records, edits)
        .iter()
        .filter_map(|field| best(field, records, edits))
        .collect::<Vec<_>>();
    if !fields.iter().any(|f| f.field == "series" && !f.value.is_null()) {
        fields.retain(|f| f.field != "number");
    }
    let mut seen = BTreeSet::new();
    let identifiers = records
        .iter()
        .flat_map(|record| record.identifiers.iter().map(|id| (id, &record.source)))
        .filter(|(id, _)| seen.insert((*id).clone()))
        .map(|(id, source)| Identified {
            kind: id.kind.clone(),
            value: id.value.clone(),
            source: source.clone(),
        })
        .collect::<Vec<_>>();
    let details = Details { identifiers, fields };
    Resolved {
        metadata: metadata(&details, records),
        details,
    }
}

fn metadata(details: &Details, records: &[Record]) -> Metadata {
    let value = |field: &str| {
        details
            .fields
            .iter()
            .find(|found| found.field == field)
            .map(|found| &found.value)
    };
    let text = |field: &str| value(field).and_then(Value::as_str).map(str::to_owned);
    let own = |field: &str| records.iter().find_map(|record| record.fields.get(field));
    Metadata {
        title: text("title").unwrap_or_default(),
        authors: value("authors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        series: text("series"),
        language: text("language"),
        publisher: text("publisher"),
        isbn: details
            .identifiers
            .iter()
            .find(|id| id.kind == "isbn")
            .map(|id| id.value.clone()),
        cover: own(COVER).and_then(Value::as_str).map(str::to_owned),
        words: own(WORDS).and_then(Value::as_u64).unwrap_or_default(),
        number: value("number").and_then(Value::as_f64),
        description: text("description"),
        date: text("date"),
        identifiers: details
            .identifiers
            .iter()
            .map(|id| Identifier {
                kind: id.kind.clone(),
                value: id.value.clone(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn record(source: Source, fields: &[(&str, Value)], identifiers: &[(&str, &str)]) -> Record {
        Record {
            source,
            fields: fields.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect(),
            identifiers: identifiers
                .iter()
                .map(|(kind, value)| Identifier {
                    kind: (*kind).to_owned(),
                    value: (*value).to_owned(),
                })
                .collect(),
        }
    }

    fn sources() -> Vec<Record> {
        vec![
            record(
                Source::File,
                &[
                    ("title", json!("The Lantern Road")),
                    ("series", json!("The River Gate")),
                    ("number", json!(3.0)),
                    (WORDS, json!(1200)),
                ],
                &[("isbn", "9780306406157")],
            ),
            record(
                Source::Plugin("shelf".to_owned()),
                &[
                    ("title", json!("Lantern Road, The")),
                    ("authors", json!(["Mara Ellison"])),
                    ("pages", json!(312)),
                ],
                &[("isbn", "9780306406157"), ("shelf", "77-b")],
            ),
        ]
    }

    fn source_of<'a>(resolved: &'a Resolved, field: &str) -> Option<&'a Source> {
        resolved
            .details
            .fields
            .iter()
            .find(|f| f.field == field)
            .map(|f| &f.source)
    }

    fn edited(field: &str, value: Value) -> Edits {
        let by = Some("bea".to_owned());
        Edits::from([(field.to_owned(), Edited { value, by })])
    }

    #[test]
    fn every_field_comes_from_the_first_source_that_has_it() {
        let found = resolve(&sources(), &Edits::new());
        assert_eq!(found.metadata.title, "The Lantern Road");
        assert_eq!(found.metadata.authors, ["Mara Ellison"]);
        assert_eq!(found.metadata.number, Some(3.0));
        assert_eq!(found.metadata.words, 1200);
        assert_eq!(source_of(&found, "title"), Some(&Source::File));
        assert_eq!(source_of(&found, "authors"), Some(&Source::Plugin("shelf".to_owned())));
        assert_eq!(source_of(&found, "pages"), Some(&Source::Plugin("shelf".to_owned())));
        assert_eq!(source_of(&found, WORDS), None);
        assert_eq!(found.details.identifiers.len(), 2);
    }

    #[test]
    fn a_persons_edit_stays_when_a_source_goes() {
        let edits = edited("title", json!("The Lamp Road"));
        let before = resolve(&sources(), &edits);
        let after = resolve(sources().get(..1).unwrap_or_default(), &edits);
        assert_eq!(before.metadata.title, "The Lamp Road");
        assert_eq!(after.metadata.title, "The Lamp Road");
        assert_eq!(
            source_of(&after, "title"),
            Some(&Source::Person(Some("bea".to_owned())))
        );
        assert_eq!(after.metadata.authors, Vec::<String>::new());
        assert_eq!(resolve(&sources(), &edits), before);
    }

    #[test]
    fn a_book_without_a_series_has_no_number() {
        let edits = edited("series", Value::Null);
        let found = resolve(&sources(), &edits);
        assert_eq!(found.metadata.series, None);
        assert_eq!(found.metadata.number, None);
        assert_eq!(
            source_of(&found, "series"),
            Some(&Source::Person(Some("bea".to_owned())))
        );
        assert_eq!(source_of(&found, "number"), None);
    }
}

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use wordperch_core::reading::checkpoint::Checkpoint;
use wordperch_core::reading::coverage::ReadRange;
use wordperch_core::reading::evidence::{self};
use wordperch_core::reading::kavita::ReadPlace;
use wordperch_core::reading::{ConfirmedRange, Failure, units};

pub(crate) fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is not text in {value}"))
}

pub(crate) fn int(value: &Value, key: &str) -> i32 {
    i32::try_from(
        value[key]
            .as_i64()
            .unwrap_or_else(|| panic!("`{key}` is not a number in {value}")),
    )
    .unwrap()
}

pub(crate) fn long(value: &Value, key: &str) -> i64 {
    value[key]
        .as_i64()
        .unwrap_or_else(|| panic!("`{key}` is not a number in {value}"))
}

pub(crate) fn items<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("`{key}` is not a list in {value}"))
}

pub(crate) fn failure(refused: Failure) -> Value {
    json!({ "failure": refused.0 })
}

pub(crate) fn ranges(value: &Value) -> Vec<ConfirmedRange> {
    items(value, "ranges")
        .iter()
        .map(|r| ConfirmedRange {
            href: text(r, "href").into(),
            start: int(r, "start"),
            end: int(r, "end"),
        })
        .collect()
}

pub(crate) fn ranges_json(ranges: &[ConfirmedRange]) -> Value {
    let mut sorted = ranges.to_vec();
    sorted.sort_by(|a, b| (&a.href, a.start).cmp(&(&b.href, b.start)));
    sorted
        .iter()
        .map(|r| json!({ "href": r.href, "start": r.start, "end": r.end }))
        .collect()
}

pub(crate) fn sections(value: &Value) -> Vec<(String, String, Option<i32>)> {
    items(value, "sections")
        .iter()
        .map(|s| {
            (
                text(s, "href").into(),
                text(s, "text").into(),
                s["end"].as_i64().map(|e| i32::try_from(e).unwrap()),
            )
        })
        .collect()
}

pub(crate) fn place_json(place: Option<&ReadPlace>) -> Value {
    place.map_or(
        Value::Null,
        |p| json!({ "href": p.href, "offset": p.offset, "at": p.at, "whole": p.whole }),
    )
}

pub(crate) fn place_of(value: &Value) -> Option<ReadPlace> {
    value.as_object().map(|_| ReadPlace {
        href: text(value, "href").into(),
        offset: int(value, "offset"),
        at: long(value, "at"),
        whole: value["whole"].as_bool().unwrap(),
    })
}

pub(crate) fn checkpoint_json(checkpoint: Option<&Checkpoint>) -> Value {
    checkpoint.map_or(Value::Null, |c| {
        json!({ "href": c.href, "offset": c.offset, "revision": c.revision, "savedBy": c.saved_by, "savedAt": c.saved_at })
    })
}

pub(crate) fn checkpoint_of(value: &Value) -> Option<Checkpoint> {
    value.as_object().map(|_| Checkpoint {
        href: text(value, "href").into(),
        offset: int(value, "offset"),
        revision: int(value, "revision"),
        saved_by: value["savedBy"].as_str().map(Into::into),
        saved_at: value["savedAt"].as_i64(),
    })
}

pub(crate) fn save_range(saved: &mut Vec<ConfirmedRange>, text: &str, incoming: &ConfirmedRange) {
    let overlaps = |r: &ConfirmedRange| r.href == incoming.href && r.end >= incoming.start && r.start <= incoming.end;
    let overlapping: Vec<ReadRange> = saved
        .iter()
        .filter(|r| overlaps(r))
        .map(|r| ReadRange {
            start: r.start,
            end: r.end,
        })
        .collect();
    let merged = evidence::merged_range(
        &units(text),
        &overlapping,
        ReadRange {
            start: incoming.start,
            end: incoming.end,
        },
    )
    .unwrap();
    saved.retain(|r| !overlaps(r));
    saved.push(ConfirmedRange {
        href: incoming.href.clone(),
        start: merged.start,
        end: merged.end,
    });
}

use std::collections::HashMap;

use serde_json::value::RawValue;

use super::decimal::Decimal;

pub(crate) type Object = HashMap<String, Box<RawValue>>;

pub(crate) fn object(raw: &str) -> Option<Object> {
    serde_json::from_str(raw).ok()
}

pub(crate) fn field_object(o: &Object, name: &str) -> Option<Object> {
    object(o.get(name)?.get())
}

pub(crate) fn array(raw: &str) -> Option<Vec<Box<RawValue>>> {
    serde_json::from_str(raw).ok()
}

pub(crate) fn text(o: &Object, name: &str) -> Option<String> {
    let raw = o.get(name)?.get().trim();
    raw.starts_with('"').then(|| serde_json::from_str(raw).ok()).flatten()
}

pub(crate) fn strings(o: &Object, name: &str) -> Option<Vec<String>> {
    array(o.get(name)?.get())?
        .iter()
        .map(|item| {
            let raw = item.get().trim();
            raw.starts_with('"').then(|| serde_json::from_str(raw).ok()).flatten()
        })
        .collect()
}

pub(crate) fn present(o: &Object, name: &str) -> bool {
    o.get(name).is_some_and(|v| v.get().trim() != "null")
}

pub(crate) fn literal(o: &Object, name: &str, value: &str) -> bool {
    o.get(name).is_some_and(|v| v.get().trim() == value)
}

pub(crate) fn decimal(o: &Object, name: &str) -> Option<Decimal> {
    let raw = o.get(name)?.get().trim();
    if raw.starts_with('"') {
        Decimal::parse(&serde_json::from_str::<String>(raw).ok()?)
    } else {
        Decimal::parse(raw)
    }
}

pub(crate) fn count(o: &Object, name: &str) -> Option<i64> {
    decimal(o, name)?.count()
}

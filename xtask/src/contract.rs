//! `cargo xtask contract`: writes the OpenAPI contract from the Rust wire types, or checks it is current.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde_json::{Map, Value};

/// Where the generated contract lives, relative to the workspace root.
pub(crate) const CONTRACT: &str = "contracts/v2/setup.openapi.json";

pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_default(Path::to_path_buf)
}

/// The contract as the Rust types describe it.
pub(crate) fn generated() -> String {
    wordperch_api::contract::to_text(&wordperch_api::openapi())
}

pub(crate) fn run(check: bool, equivalent: Option<&Path>) -> anyhow::Result<()> {
    let path = root().join(CONTRACT);
    let text = generated();
    if let Some(other) = equivalent {
        let theirs: Value = serde_json::from_slice(&fs::read(other).with_context(|| other.display().to_string())?)?;
        let ours: Value = serde_json::from_str(&text)?;
        let mut differences = Vec::new();
        compare(&normalize(&ours), &normalize(&theirs), "#", &mut differences);
        // WordPerch's own annotations (x-wordperch-*) are new in the Rust contract; the API is the same. So are
        // the schemas only the WebSockets of `x-wordperch-websockets` use.
        let sockets = socket_schemas(&ours);
        differences.retain(|d| {
            let Some(here) = d.strip_suffix(": only in the Rust types") else {
                return true;
            };
            !(here.contains("/x-wordperch-")
                || here
                    .strip_prefix("#/components/schemas/")
                    .is_some_and(|name| sockets.contains(name)))
        });
        if differences.is_empty() {
            eprintln!("contract: the Rust types describe the same API as {}", other.display());
            return Ok(());
        }
        for difference in differences.iter().take(40) {
            eprintln!("contract: {difference}");
        }
        bail!("{} differences from {}", differences.len(), other.display());
    }
    if check {
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current != text {
            bail!("{CONTRACT} is out of date with the Rust wire types; run `tools/dev/cargo xtask contract`");
        }
        eprintln!("contract: {CONTRACT} matches the Rust wire types");
        return Ok(());
    }
    fs::write(&path, text)?;
    eprintln!("contract: wrote {CONTRACT}");
    Ok(())
}

/// The component schemas only the sockets use: those `x-wordperch-websockets` refers to, directly or
/// through each other, and no path does.
fn socket_schemas(contract: &Value) -> BTreeSet<String> {
    fn refs(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(object) => {
                if let Some(Value::String(target)) = object.get("$ref")
                    && let Some(name) = target.strip_prefix("#/components/schemas/")
                {
                    out.push(name.to_owned());
                }
                object.values().for_each(|v| refs(v, out));
            }
            Value::Array(items) => items.iter().for_each(|v| refs(v, out)),
            _ => {}
        }
    }
    let reachable = |roots: Option<&Value>| {
        let mut seen = BTreeSet::new();
        let mut queue = Vec::new();
        if let Some(roots) = roots {
            refs(roots, &mut queue);
        }
        while let Some(name) = queue.pop() {
            if seen.insert(name.clone())
                && let Some(schema) = contract.pointer(&format!("/components/schemas/{name}"))
            {
                refs(schema, &mut queue);
            }
        }
        seen
    };
    let from_paths = reachable(contract.get("paths"));
    reachable(contract.get("x-wordperch-websockets"))
        .into_iter()
        .filter(|name| !from_paths.contains(name))
        .collect()
}

const ANNOTATIONS: &[&str] = &[
    "description",
    "default",
    "readOnly",
    "writeOnly",
    "deprecated",
    "examples",
    "title",
];

/// A form two schemas share exactly when they mean the same: key order and the order of `required`
/// don't matter, and the three ways of writing "or null" are one.
pub(crate) fn normalize(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Object(object) => {
            let mut x: Map<String, Value> = object.iter().map(|(k, v)| (k.clone(), normalize(v))).collect();
            if let Some(Value::Array(required)) = x.get_mut("required") {
                required.sort_by_key(ToString::to_string);
                if required.is_empty() {
                    x.remove("required");
                }
            }
            if let Some(Value::Array(kinds)) = x.get("type").cloned()
                && kinds.len() == 2
                && kinds.contains(&Value::from("null"))
                && !x.contains_key("enum")
                && !x.contains_key("const")
            {
                let other = kinds.iter().find(|k| *k != "null").cloned().unwrap_or_default();
                let mut inner = Map::new();
                let mut outer = Map::new();
                for (k, v) in x {
                    if ANNOTATIONS.contains(&k.as_str()) {
                        outer.insert(k, v);
                    } else if k != "type" {
                        inner.insert(k, v);
                    }
                }
                inner.insert("type".into(), other);
                outer.insert("anyOf".into(), serde_json::json!([inner, { "type": "null" }]));
                x = outer;
            }
            for key in ["oneOf", "anyOf"] {
                let null = serde_json::json!({ "type": "null" });
                if let Some(Value::Array(alternatives)) = x.get(key).cloned()
                    && alternatives.len() == 2
                    && alternatives.contains(&null)
                {
                    let mut other = alternatives.iter().find(|a| **a != null).cloned().unwrap_or_default();
                    x.remove(key);
                    let validations: Vec<String> = x
                        .keys()
                        .filter(|k| !ANNOTATIONS.contains(&k.as_str()))
                        .cloned()
                        .collect();
                    if !validations.is_empty()
                        && let Value::Object(inner) = &mut other
                        && !inner.contains_key("$ref")
                    {
                        for k in validations {
                            if let Some(v) = x.remove(&k) {
                                inner.insert(k, v);
                            }
                        }
                        other = normalize(&Value::Object(inner.clone()));
                    }
                    x.insert("anyOf".into(), serde_json::json!([other, null]));
                }
            }
            let mut sorted: Vec<(String, Value)> = x.into_iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(sorted.into_iter().collect())
        }
        other => other.clone(),
    }
}

fn compare(ours: &Value, theirs: &Value, at: &str, out: &mut Vec<String>) {
    match (ours, theirs) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                let here = format!("{at}/{}", key.replace('~', "~0").replace('/', "~1"));
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => compare(x, y, &here, out),
                    (Some(_), None) => out.push(format!("{here}: only in the Rust types")),
                    (None, Some(_)) => out.push(format!("{here}: missing from the Rust types")),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                compare(x, y, &format!("{at}/{i}"), out);
            }
        }
        _ if ours == theirs => {}
        _ => out.push(format!("{at}: {} != {}", short(ours), short(theirs))),
    }
}

fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.len() > 160 {
        format!("{}…", &text[..text.floor_char_boundary(160)])
    } else {
        text
    }
}

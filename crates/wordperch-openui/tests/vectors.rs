//! Checks the parser against the vectors recorded from the reference library (`tests/fixtures/openui/vectors.json`).
//! A program the vectors mark `dynamic` must be refused; every other program must be read exactly as the library
//! read it: the decision, the step that refused it, the diagnostics and every value.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize as _;
use serde_json::{Map, Value as Json, json};
use wordperch_openui::{Element, Rejection, Value, answer, compose, forms, parse, tree};

fn vectors() -> Json {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/openui/vectors.json");
    let text = std::fs::read_to_string(path).unwrap();
    let mut reader = serde_json::Deserializer::from_str(&text);
    reader.disable_recursion_limit();
    Json::deserialize(&mut reader).unwrap()
}

/// A value as the vectors write it. With `short`, a string over 64 UTF-16 units is written as its length.
fn encode(value: &Value, short: bool) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Number(n) if n.is_finite() => json!(n),
        Value::Number(n) if n.is_nan() => json!({ "number": "NaN" }),
        Value::Number(n) => json!({ "number": if *n > 0.0 { "Infinity" } else { "-Infinity" } }),
        Value::String(s) if short && s.encode_utf16().count() > 64 => json!({ "length": s.encode_utf16().count() }),
        Value::String(s) => json!(s.as_ref()),
        Value::Array(items) => Json::Array(items.iter().map(|v| encode(v, short)).collect()),
        Value::Object(pairs) => {
            json!({ "object": pairs.iter().map(|(k, v)| (k.clone(), encode(v, short))).collect::<Map<_, _>>() })
        }
        Value::Element(e) => element(e, short),
    }
}

fn element(e: &Element, short: bool) -> Json {
    let props: Map<_, _> = e.props.iter().map(|(k, v)| (k.clone(), encode(v, short))).collect();
    json!({ "component": e.name, "props": props })
}

/// Numbers compare by value; `-0.0` and `0.0` are the same JSON.
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(x), Json::Number(y)) => x.as_f64() == y.as_f64(),
        (Json::Array(x), Json::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|((ka, a), (kb, b))| ka == kb && same(a, b))
        }
        _ => a == b,
    }
}

/// What the parser makes of one program, in the vectors' shape, or `None` when it refused it as outside the fragment.
fn outcome(program: &str) -> Option<Json> {
    let parsed = parse(program).ok()?;
    let meta = &parsed.meta;
    let mut out = json!({ "meta": {
        "hasRoot": parsed.root.is_some(),
        "incomplete": meta.incomplete,
        "errors": meta.errors.iter().map(|e| e.wire()).collect::<Vec<_>>(),
        "unresolved": meta.unresolved,
        "orphaned": meta.orphaned,
    }});
    match tree(program) {
        Ok(children) => out["accepted"] = children.iter().map(|c| element(c, false)).collect(),
        Err(rejection) => out["rejected"] = json!(rejection.stage()),
    }
    Some(out)
}

/// Checks one recorded program, returning a description of the difference.
fn check(case: &Json) -> Result<(), String> {
    let program = case["program"].as_str().unwrap();
    let dynamic = case.get("dynamic").and_then(Json::as_bool).unwrap_or(false);
    match outcome(program) {
        None if dynamic => Ok(()),
        None => Err(format!("refused as dynamic: {program:?}")),
        Some(_) if dynamic => Err(format!("read a dynamic program: {program:?}")),
        Some(got) => {
            let expected: Map<_, _> = case
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, _)| !matches!(k.as_str(), "name" | "program" | "dynamic"))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if same(&got, &Json::Object(expected.clone())) {
                Ok(())
            } else {
                Err(format!(
                    "{program:?}\n  expected {}\n  got      {got}",
                    Json::Object(expected)
                ))
            }
        }
    }
}

fn check_all(section: &str) {
    let vectors = vectors();
    let cases = vectors[section].as_array().unwrap();
    assert_ne!(cases.len(), 0, "no {section} vectors");
    let failures: Vec<String> = cases.iter().filter_map(|c| check(c).err()).collect();
    assert!(
        failures.is_empty(),
        "{} of {} {section} vectors differ:\n{}",
        failures.len(),
        cases.len(),
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn programs_read_as_the_library_reads_them() {
    check_all("tree");
}

#[test]
fn fuzzed_programs_read_as_the_library_reads_them() {
    check_all("fuzz");
}

#[test]
fn large_programs_read_as_the_library_reads_them() {
    for case in vectors()["large"].as_array().unwrap() {
        let part = case["part"].as_str().unwrap();
        let count = usize::try_from(case["count"].as_u64().unwrap()).unwrap();
        let body = vec![part; count].join(case["separator"].as_str().unwrap());
        let program = format!(
            "{}{body}{}",
            case["prefix"].as_str().unwrap(),
            case["suffix"].as_str().unwrap()
        );
        let got = match tree(&program) {
            Ok(children) => {
                let short = |c: Option<&Arc<Element>>| c.map_or(Json::Null, |c| element(c, true));
                json!({ "accepted": { "children": children.len(), "first": short(children.first()), "last": short(children.last()) } })
            }
            Err(rejection) => json!({ "rejected": rejection.stage() }),
        };
        let key = if case.get("accepted").is_some() {
            "accepted"
        } else {
            "rejected"
        };
        assert!(
            same(&got[key], &case[key]),
            "{}: expected {}, got {got}",
            case["name"],
            case[key]
        );
    }
}

#[test]
fn answer_layouts_match() {
    for case in vectors()["answer"].as_array().unwrap() {
        let expected: Vec<&str> = case["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        assert_eq!(answer(case["source"].as_str()), expected, "{}", case["source"]);
    }
}

#[test]
fn study_pages_compose_alike() {
    let strings = |v: &Json| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    for case in vectors()["compose"].as_array().unwrap() {
        let (blocks, questions) = (strings(&case["blocks"]), strings(&case["questions"]));
        let blocks: Vec<&str> = blocks.iter().map(String::as_str).collect();
        let questions: Vec<&str> = questions.iter().map(String::as_str).collect();
        let got = compose(&blocks, &questions);
        if case.get("refused").is_some() {
            assert!(got.is_err(), "{case}");
        } else {
            let composed = got.unwrap();
            assert_eq!(
                json!({ "blocks": composed.blocks, "questions": composed.questions }),
                case["order"],
                "{case}"
            );
        }
    }
}

#[test]
fn forms_match() {
    let got: Map<_, _> = forms().iter().map(|f| (f.name.clone(), json!(f.fields))).collect();
    assert_eq!(Json::Object(got), vectors()["forms"]);
}

#[test]
fn refused_programs_never_reach_wordperch() {
    assert_eq!(
        tree("root = Stack([Summary(), Mutation()])"),
        Err(Rejection::Unsupported)
    );
    assert_eq!(
        tree("root = Stack([x])\nx = true ? Summary() : Recall()"),
        Err(Rejection::Unsupported)
    );
}

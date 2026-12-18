//! The reader's no-model Intelligence against the vectors Kotlin answered (`tests/fixtures/assistant/vectors.json`,
//! made by the Kotlin server's `AssistantVectorsTest`): the scope read from an edition's rows, X-Ray's index, debriefs,
//! recap scopes, chapter titles, sentences, and the patterns of the assistant's turns.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use wordperch_domain::intelligence::debrief::{chapter_debrief, sentence_around};
use wordperch_domain::intelligence::recap::{chapter_title, recap_scopes};
use wordperch_domain::intelligence::scope::{Note, Scope, ask_scope};
use wordperch_domain::intelligence::turns;
use wordperch_domain::intelligence::xray::xray_index;
use wordperch_domain::kotlin;
use wordperch_domain::reading::units;

fn vectors() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/assistant/vectors.json");
    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

fn int(value: &Value) -> i32 {
    i32::try_from(value.as_i64().unwrap()).unwrap()
}

fn list(value: &Value) -> &Vec<Value> {
    value.as_array().unwrap()
}

/// The edition's blocks by section, in `ORDER BY spine_index, start_utf16`.
fn blocks(case: &Value, sections: &[(String, String)]) -> HashMap<String, Vec<(i32, i32)>> {
    let mut all: Vec<(usize, i32, String, i32)> = case["blocks"].as_array().map_or_else(Vec::new, |b| {
        b.iter()
            .map(|b| {
                let href = text(&b["href"]);
                let spine = sections.iter().position(|(h, _)| *h == href).unwrap();
                (spine, int(&b["start"]), href, int(&b["end"]))
            })
            .collect()
    });
    all.sort_by_key(|&(spine, start, _, _)| (spine, start));
    let mut out: HashMap<String, Vec<(i32, i32)>> = HashMap::new();
    for (_, start, href, end) in all {
        out.entry(href).or_default().push((start, end));
    }
    out
}

fn scope_of(case: &Value) -> Scope {
    let sections: Vec<(String, String)> = list(&case["sections"])
        .iter()
        .map(|s| (text(&s["href"]), text(&s["text"])))
        .collect();
    let mut notes: Vec<Note> = list(&case["notes"])
        .iter()
        .map(|n| Note {
            id: String::new(),
            href: text(&n["href"]),
            start: int(&n["start"]),
            end: int(&n["end"]),
            quote: text(&n["quote"]),
            body: text(&n["body"]),
            chapter: n["chapter"].as_i64().map(|c| i32::try_from(c).unwrap()),
            placement: None,
        })
        .collect();
    notes.sort_by(|a, b| a.href.cmp(&b.href).then(a.start.cmp(&b.start)));
    let place = case["place"].as_object().map(|p| {
        let offset = if p["whole"].as_bool().unwrap() {
            i32::MAX
        } else {
            int(&p["offset"])
        };
        (text(&p["href"]), offset)
    });
    let blocks = blocks(case, &sections);
    ask_scope(
        &sections,
        &blocks,
        place.as_ref().map(|(h, o)| (h.as_str(), *o)),
        &notes,
    )
    .unwrap()
}

fn summary(scope: &Scope) -> Value {
    json!({
        "upTo": scope.up_to,
        "passages": scope.passages.iter().map(|p| json!({
            "chapter": p.chapter, "href": p.href, "start": p.start, "end": p.end, "length": p.text.len(),
        })).collect::<Vec<_>>(),
        "notes": scope.notes.iter().map(|n| json!({"href": n.href, "start": n.start, "end": n.end})).collect::<Vec<_>>(),
    })
}

fn check_scope(n: usize, case: &Value) {
    let scope = scope_of(case);
    assert_eq!(summary(&scope), case["scope"], "case {n}: the scope");
    for ask in list(&case["xray"]) {
        let which = text(&ask["scope"]);
        let href = ask["href"].as_str();
        let (from, to) = (
            ask["from"].as_i64().map(|v| i32::try_from(v).unwrap()),
            ask["to"].as_i64().map(|v| i32::try_from(v).unwrap()),
        );
        let got = match xray_index(&scope, &which, href, from, to) {
            Ok(index) => json!({ "index": index }),
            Err(failure) => json!({ "failure": failure.0 }),
        };
        let expected = ask
            .get("index")
            .map_or_else(|| json!({ "failure": ask["failure"] }), |i| json!({ "index": i }));
        assert_eq!(got, expected, "case {n}: X-Ray {ask}");
    }
    for (chapter, expected) in list(&case["debriefs"]).iter().enumerate() {
        let got = serde_json::to_value(chapter_debrief(&scope, i32::try_from(chapter).unwrap())).unwrap();
        assert_eq!(&got, expected, "case {n}: debrief {chapter}");
    }
    for (i, expected) in list(&case["titles"]).iter().enumerate() {
        let got = chapter_title(&scope, i32::try_from(i + 1).unwrap());
        assert_eq!(json!(got), *expected, "case {n}: title {}", i + 1);
    }
    let completions: Vec<(String, i64)> = list(&case["completions"])
        .iter()
        .map(|c| (text(&c["href"]), c["at"].as_i64().unwrap()))
        .collect();
    let recap = serde_json::to_value(recap_scopes(&scope, &completions)).unwrap();
    assert_eq!(recap, case["recap"], "case {n}: recap");
    for s in list(&case["sentences"]) {
        let passage = &scope.passages[usize::try_from(s["passage"].as_u64().unwrap()).unwrap()];
        let at = usize::try_from(s["at"].as_u64().unwrap()).unwrap();
        let got = kotlin::from_units(&sentence_around(&passage.text, at));
        assert_eq!(got, text(&s["sentence"]), "case {n}: sentence {s}");
    }
}

#[test]
fn scopes_answer_as_kotlin_does() {
    let vectors = vectors();
    let cases = list(&vectors["scopes"]);
    assert!(cases.len() > 50);
    for (n, case) in cases.iter().enumerate() {
        check_scope(n, case);
    }
}

#[test]
fn queries_read_as_kotlin_reads_them() {
    let vectors = vectors();
    for case in list(&vectors["queries"]) {
        let query = units(&text(&case["query"]));
        let got = json!({
            "query": case["query"],
            "pace": turns::pace(&query),
            "chapter": turns::chapter(&query),
            "ordinal": turns::ordinal(&query),
            "cancels": turns::cancels(&query),
            "opens": turns::contains_ignoring_case(&query, "open"),
        });
        assert_eq!(&got, case);
    }
}

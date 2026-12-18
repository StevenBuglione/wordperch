//! Study's pages against what Kotlin builds (`tests/fixtures/assistant/study.json`, written by the server's
//! `StudyVectorsTest`) for the scopes of `ask.json`: recaps, quizzes and highlights explained, with no model, with a
//! careful model's lines and with lines that must be dropped; and a quiz answered question by question. Pages Kotlin
//! keeps only as a digest are checked by digesting Rust's the same way: SHA-256 of the compact JSON.

#![allow(clippy::unwrap_used, reason = "a vector that doesn't parse fails the test")]

use std::path::PathBuf;

use serde_json::Value;
use sha2::{Digest, Sha256};
use wordperch_domain::intelligence::ask::study_sources;
use wordperch_domain::intelligence::scope::{Note, Passage, Scope};
use wordperch_domain::intelligence::study::{
    StudyDraft, StudyHistory, StudyLine, StudyRecord, StudyRequest, build_study_page,
};
use wordperch_domain::reading::units;
use wordperch_intelligence::tasks::wire::{Mode, Wire};

fn fixture(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/assistant")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn int(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap()).unwrap()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}

fn scope_of(v: &Value) -> Scope {
    Scope {
        up_to: v["upTo"].as_i64().map(|u| i32::try_from(u).unwrap()),
        passages: v["passages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Passage {
                chapter: int(&p["chapter"]),
                href: text(&p["href"]),
                start: int(&p["start"]),
                end: int(&p["end"]),
                text: units(p["text"].as_str().unwrap()),
            })
            .collect(),
        notes: v["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| Note {
                id: text(&n["id"]),
                href: text(&n["href"]),
                start: int(&n["start"]),
                end: int(&n["end"]),
                quote: text(&n["quote"]),
                body: text(&n["body"]),
                chapter: n["chapter"].as_i64().map(|c| i32::try_from(c).unwrap()),
                placement: n["placement"].as_str().map(str::to_owned),
            })
            .collect(),
    }
}

fn digest(value: &Value) -> String {
    let compact = serde_json::to_string(value).unwrap();
    let hex: Vec<String> = Sha256::digest(compact.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{}", hex.concat())
}

fn check(got: &Value, expected: &Value, what: &str) {
    match expected.as_str().filter(|s| s.starts_with("sha256:")) {
        Some(hash) => assert_eq!(digest(got), hash, "{what}: {got}"),
        None => assert_eq!(got, expected, "{what}"),
    }
}

fn draft(v: &Value) -> StudyDraft {
    StudyDraft {
        items: v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| StudyLine {
                source: usize::try_from(l["source"].as_i64().unwrap()).unwrap_or(usize::MAX),
                component: text(&l["component"]),
                point: text(&l["point"]),
                prompt: text(&l["prompt"]),
                answer: text(&l["answer"]),
            })
            .collect(),
    }
}

fn compose(blocks: &[&str], questions: &[&str]) -> Option<(Vec<usize>, Vec<usize>)> {
    wordperch_openui::compose(blocks, questions)
        .ok()
        .map(|c| (c.blocks, c.questions))
}

#[test]
fn study_pages_match_kotlins() {
    let asked = fixture("ask.json");
    let study = fixture("study.json");
    let books = study["books"].as_array().unwrap();
    for (n, book) in books.iter().enumerate() {
        let scope = scope_of(&asked["books"][n]["scope"]);
        for (c, case) in book["cases"].as_array().unwrap().iter().enumerate() {
            let request: StudyRequest = serde_json::from_value(case["request"].clone()).unwrap();
            let record: StudyRecord = serde_json::from_value(case["record"].clone()).unwrap();
            let what = format!("book {n} case {c} {}", case["request"]);
            let sources = study_sources(&scope, &request.sources());
            check(&sources.wire(Mode::Full), &case["sources"], &format!("{what} sources"));
            let page = |d: Option<&StudyDraft>| {
                build_study_page(&request, scope.up_to, &sources, d, &record, record.complete, compose).wire(Mode::Full)
            };
            check(&page(None), &case["page"], &what);
            for (d, written) in case["drafts"].as_array().unwrap().iter().enumerate() {
                let lines = draft(&written["draft"]);
                check(&page(Some(&lines)), &written["page"], &format!("{what} draft {d}"));
            }
        }
    }
}

#[test]
fn quizzes_are_graded_as_kotlin_grades_them() {
    let study = fixture("study.json");
    let mut graded = 0;
    for (n, book) in study["books"].as_array().unwrap().iter().enumerate() {
        let history = &book["history"];
        if history.is_null() {
            continue;
        }
        let mut state: StudyHistory = serde_json::from_value(history["start"].clone()).unwrap();
        assert_eq!(state.wire(Mode::Lean), history["start"], "book {n} start");
        for (i, step) in history["answers"].as_array().unwrap().iter().enumerate() {
            let input: StudyRequest = serde_json::from_value(step["input"].clone()).unwrap();
            let answered = state.answer(&input).unwrap();
            assert_eq!(
                answered.history.wire(Mode::Lean),
                step["history"],
                "book {n} answer {i}"
            );
            check(
                &answered.page.wire(Mode::Full),
                &step["page"],
                &format!("book {n} page {i}"),
            );
            assert_eq!(answered.history.summary().wire(Mode::Lean), step["summary"]);
            state = answered.history;
            graded += 1;
        }
        let other_round = StudyRequest {
            mode: "grade".into(),
            session: Some("other".into()),
            picks: vec![0],
            ..StudyRequest::default()
        };
        assert_eq!(state.answer(&other_round).err(), history["stale"].as_str());
    }
    assert!(graded > 10, "the vectors grade quizzes");
}

#![expect(clippy::unwrap_used, reason = "a vector that doesn't parse fails the test")]

use std::path::PathBuf;

use serde_json::Value;
use sha2::{Digest, Sha256};
use wordperch_core::reading::units;
use wordperch_intelligence::rules::ask::study_sources;
use wordperch_intelligence::rules::scope::{Note, Passage, Scope};
use wordperch_intelligence::rules::study::{
    Progress, StudyDraft, StudyHistory, StudyLine, StudyRecord, StudyRequest, build_study_page,
};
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
        numbered: true,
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

fn without_codes(got: &Value) -> Value {
    let kept = |(key, value): (&String, &Value)| {
        let said = match key.as_str() {
            "code" => "message",
            _ => return Some((key.clone(), without_codes(value))),
        };
        assert!(got[said].is_string(), "{key} comes with {said}");
        None
    };
    match got {
        Value::Object(all) => Value::Object(all.iter().filter_map(kept).collect()),
        Value::Array(all) => all.iter().map(without_codes).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => got.clone(),
    }
}

fn check(got: &Value, expected: &Value, what: &str) {
    let got = &without_codes(got);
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

#[test]
fn study_pages_match_the_vectors() {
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
                build_study_page(
                    &request,
                    scope.up_to,
                    &sources,
                    d,
                    Progress::new(&record, record.complete),
                )
                .wire(Mode::Full)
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
fn quizzes_are_graded_as_the_vectors_say() {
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

fn line(source: usize, point: &str, prompt: &str, answer: &str) -> StudyLine {
    StudyLine {
        source,
        component: "Recap".into(),
        point: point.into(),
        prompt: prompt.into(),
        answer: answer.into(),
    }
}

fn first_book() -> Scope {
    scope_of(fixture("ask.json").pointer("/books/0/scope").unwrap())
}

#[test]
fn a_chosen_model_is_never_replaced_by_computed_study() {
    let scope = first_book();
    let record = StudyRecord::default();
    for mode in ["recap", "quiz"] {
        let request = StudyRequest {
            mode: mode.into(),
            ..StudyRequest::default()
        };
        let sources = study_sources(&scope, &request.sources());
        let page = |d: Option<&StudyDraft>| {
            build_study_page(
                &request,
                scope.up_to,
                &sources,
                d,
                Progress::new(&record, record.complete),
            )
        };
        let computed = page(None);
        assert!(!computed.generated());
        assert!(!computed.blocks.is_empty() || !computed.questions.is_empty(), "{mode}");
        for items in [
            Vec::new(),
            vec![line(0, "Dragons burned Paris.", "Did dragons burn Paris?", "dragons")],
        ] {
            let refused = page(Some(&StudyDraft { items }));
            assert!(!refused.generated(), "{mode}");
            assert!(refused.blocks.is_empty() && refused.questions.is_empty(), "{mode}");
        }
    }
}

#[test]
fn a_model_quiz_keeps_its_good_questions_and_drops_the_rest() {
    let scope = first_book();
    let record = StudyRecord::default();
    let request = StudyRequest {
        mode: "quiz".into(),
        ..StudyRequest::default()
    };
    let sources = study_sources(&scope, &request.sources());
    let ferry = sources
        .iter()
        .position(|s| s.quote.starts_with("The ferry left"))
        .unwrap();
    let draft = StudyDraft {
        items: vec![
            line(ferry, "", "Where did the ferry carrying Wren leave?", "Calder Point"),
            line(ferry, "", "Did dragons burn Paris?", "dragons"),
        ],
    };
    let page = build_study_page(
        &request,
        scope.up_to,
        &sources,
        Some(&draft),
        Progress::new(&record, record.complete),
    );
    assert_eq!(page.questions.len(), 1);
    assert!(page.questions.iter().all(|q| q.ai));
}

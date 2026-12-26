use super::*;

fn request(task: &str) -> TaskRequest {
    TaskRequest::new("r1", task, vec!["The lamp was lit.".into(), "She left at dawn.".into()])
}

#[test]
fn explain_parses_only_its_own_fields() {
    let format = RouterFormat::of(&request("explain")).unwrap();
    assert_eq!(format.name, "explanation");
    assert_eq!(
        format.schema.as_ref().unwrap().to_string(),
        r#"{"type":"object","properties":{"meaning":{"type":"string"},"evidence":{"type":"string"}},"required":["meaning","evidence"],"additionalProperties":false}"#
    );
    let draft = format.draft(r#"{"meaning":" Lit. ","evidence":"The lamp"}"#, "");
    assert_eq!(
        draft,
        Some(Draft::Explanation {
            meaning: "Lit.".into(),
            evidence: "The lamp".into()
        })
    );
    assert_eq!(format.draft(r#"{"meaning":"x","evidence":"y","more":1}"#, ""), None);
    assert_eq!(format.draft(r#"{"meaning":"","evidence":"y"}"#, ""), None);
}

#[test]
fn a_form_is_sent_as_written_and_comes_back_as_data() {
    let mut tidy = request("tidy");
    tidy.written = Some(Written {
        name: "notes",
        instructions: "Fill in the form.".into(),
        prompt: "What was read.".into(),
        schema: json!({"type": "object", "properties": {"notes": {"type": "array"}, "aside": {"type": "string"}},
            "required": ["notes", "aside"], "additionalProperties": false}),
        extras: &["aside"],
        budget: 900,
    });
    let format = RouterFormat::of(&tidy).unwrap();
    assert_eq!((format.name, format.budget), ("notes", 900));
    assert_eq!(format.instructions(&tidy), "Fill in the form.");
    assert_eq!(format.prompt(&tidy), "What was read.");
    for kept in [
        json!({"notes": [1], "aside": "So."}),
        json!({"notes": [1]}),
        json!({"notes": [1], "aside": null}),
    ] {
        assert_eq!(format.draft(&kept.to_string(), ""), Some(Draft::Data(kept)));
    }
    for broken in [
        "",
        "Sorry.",
        r#"{"notes":["#,
        r#"{"notes":[],"more":1}"#,
        r#"{"aside":"So."}"#,
        "{}",
        "[]",
    ] {
        assert_eq!(format.draft(broken, ""), None, "{broken}");
    }
}

#[test]
fn answers_cite_passages_once_each() {
    let mut ask = request("ask");
    ask.question = Some("Who left?".into());
    let format = RouterFormat::of(&ask).unwrap();
    assert_eq!(format.ask.as_deref(), Some("Question: Who left?"));
    let reply = r#"{"title":"She","subtitle":"","facts":[" a ",""],"because":"She left.","citations":[{"passage":2,"label":"dawn"},{"passage":"2","label":"again"}],"followUps":[]}"#;
    let Some(Draft::Answer { facts, citations, .. }) = format.draft(reply, "") else {
        panic!("no answer")
    };
    assert_eq!(facts, ["a"]);
    assert_eq!(
        citations,
        [Citation {
            passage: 1,
            label: "dawn".into()
        }]
    );
    ask.prose = true;
    let prose = RouterFormat::of(&ask).unwrap();
    assert!(prose.prose());
    assert!(matches!(prose.draft("  [1] Yes. ", "why"), Some(Draft::Prose { text, .. }) if text == "[1] Yes."));
}

#[test]
fn a_quiz_set_needs_questions() {
    let mut quiz = request("quiz");
    quiz.study = Some(StudySpec {
        mode: "quiz".into(),
        count: 2,
        lens: None,
        depth: None,
        focus: vec!["Context".into(), "Reasoning".into()],
    });
    let format = RouterFormat::of(&quiz).unwrap();
    assert_eq!(format.budget, 530);
    assert!(format.instruction.ends_with(
        "Revisit these skills where they fit: Context, Reasoning. Every quote must be copied character for character. Use each kind only as listed."
    ));
    let good = r#"{"items":[{"passage":1,"kind":"Context","point":"Lit","prompt":"What was lit?","quote":"lamp"}]}"#;
    assert!(matches!(format.draft(good, ""), Some(Draft::StudySet(items)) if items.len() == 1));
    let bad = r#"{"items":[{"passage":1,"kind":"Context","point":"Lit","prompt":"Lit.","quote":"lamp"}]}"#;
    assert_eq!(format.draft(bad, ""), None);
}

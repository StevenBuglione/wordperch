//! What the provider does, natively, with a stand-in model. The provider contract kit (slice 8) runs the whole contract
//! against the component; these cover the provider's own rules: the refusals that send the model nothing, the
//! grounding check and failures that never carry the passage.

use std::cell::Cell;

use crate::provider::{Model, declaration, models, run};
use crate::wordperch::plugin::provider_types::{Draft, Location, ModelSource, ProviderFailure, TaskRequest};

const TEXT: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";
const READER: &str = "5eef5000-0000-4000-8000-0000000000ad";

/// A first-sentence stand-in model, which can go offline, be not ready or answer something else.
#[derive(Default)]
struct StandIn {
    offline: bool,
    asleep: bool,
    reply: Option<&'static str>,
    calls: Cell<u32>,
}

impl Model for StandIn {
    fn name(&self) -> String {
        "first-sentence-1".into()
    }

    fn ready(&self) -> bool {
        !self.asleep
    }

    fn complete(&self, _instructions: &str, passage: &str) -> Result<String, String> {
        self.calls.set(self.calls.get() + 1);
        if self.offline {
            return Err("connection refused".into());
        }
        if let Some(reply) = self.reply {
            return Ok(reply.into());
        }
        let text = passage.trim();
        let sentence = text.split_once(". ").map_or(text, |(before, _)| before);
        let sentence = sentence.strip_suffix('.').unwrap_or(sentence).trim();
        Ok(serde_json::json!({
            "meaning": format!("In plain words: {sentence}."),
            "evidence": sentence,
            "answer": sentence,
            "because": format!("The passage says so: {sentence}."),
        })
        .to_string())
    }
}

fn request(task: &str) -> TaskRequest {
    TaskRequest {
        reader: READER.into(),
        task: task.into(),
        passages: vec![TEXT.into()],
        language: "en".into(),
        model: None,
        question: (task == "ask").then(|| "Who has the key?".into()),
        study: false,
    }
}

fn problem(failure: ProviderFailure) -> (String, Option<String>) {
    (failure.problem, failure.detail)
}

#[test]
fn it_explains_and_answers_from_the_passage() {
    let model = StandIn::default();
    let explained = run(&model, &request("explain")).expect("an explanation");
    let Draft::Explanation((meaning, evidence)) = explained.draft else {
        panic!("not an explanation")
    };
    assert_eq!(evidence, "Mara left the old iron key with Jory beside the river");
    assert!(meaning.starts_with("In plain words: "));
    assert_eq!(explained.usage.model.as_deref(), Some("first-sentence-1"));

    let answered = run(&model, &request("ask")).expect("an answer");
    let Draft::Answer(answer) = answered.draft else {
        panic!("not an answer")
    };
    assert_eq!(answer.title, "Mara left the old iron key with Jory beside the river");
    assert_eq!(
        (answer.citations[0].passage, answer.citations[0].label.as_str()),
        (0, "Where it happens")
    );
}

#[test]
fn what_it_cant_do_is_refused_before_the_model_is_asked() {
    let model = StandIn::default();
    let unsupported = |request: TaskRequest| problem(run(&model, &request).unwrap_err());
    assert_eq!(unsupported(request("summarise")), ("unsupported".into(), None));
    assert_eq!(
        unsupported(TaskRequest {
            study: true,
            ..request("explain")
        }),
        ("unsupported".into(), None)
    );
    assert_eq!(
        unsupported(TaskRequest {
            passages: Vec::new(),
            ..request("explain")
        }),
        ("unsupported".into(), None)
    );
    assert_eq!(
        unsupported(TaskRequest {
            question: Some(" \u{a0}".into()),
            ..request("ask")
        }),
        ("unsupported".into(), None)
    );
    let other = TaskRequest {
        model: Some("another".into()),
        ..request("explain")
    };
    assert_eq!(unsupported(other), ("unsupported".into(), Some("another model".into())));
    let asleep = StandIn {
        asleep: true,
        ..StandIn::default()
    };
    assert_eq!(
        problem(run(&asleep, &request("explain")).unwrap_err()),
        ("unavailable".into(), None)
    );
    assert_eq!(model.calls.get() + asleep.calls.get(), 0, "nothing was sent");
}

#[test]
fn a_reply_that_isnt_grounded_or_an_object_fails_without_the_passage() {
    let offline = StandIn {
        offline: true,
        ..StandIn::default()
    };
    assert_eq!(
        problem(run(&offline, &request("explain")).unwrap_err()),
        ("unavailable".into(), None)
    );
    for (reply, task, detail) in [
        ("[1, 2]", "explain", "The model's reply was not a JSON object"),
        ("Mara left", "ask", "The model's reply was not a JSON object"),
        (
            r#"{"meaning":"Keys.","evidence":"a key under the bridge"}"#,
            "explain",
            "ungrounded",
        ),
        (r#"{"meaning":" ","evidence":"Mara left"}"#, "explain", "ungrounded"),
        (r#"{"answer":"  ","because":"Mara left"}"#, "ask", "ungrounded"),
    ] {
        let model = StandIn {
            reply: Some(reply),
            ..StandIn::default()
        };
        let (code, said) = problem(run(&model, &request(task)).unwrap_err());
        assert_eq!((code.as_str(), said.as_deref()), ("failed", Some(detail)), "{reply}");
        assert!(!said.unwrap_or_default().contains("Mara"));
    }
}

#[test]
fn the_declaration_and_models_are_as_declared() {
    let declared = declaration();
    assert_eq!(
        (declared.id.as_str(), declared.label.as_str()),
        ("hello-provider", "Hello Provider")
    );
    assert!(matches!(declared.destination, Location::Local));
    assert_eq!(
        declared.tasks.iter().map(|t| t.task.as_str()).collect::<Vec<_>>(),
        ["explain", "ask"]
    );
    assert_eq!(declared.disclosure.data_handling, "Passages stay on your server.");
    assert_eq!(declared.branding.map(|b| b.monogram), Some("H".into()));
    assert!(matches!(
        declared.models.map(|m| m.source),
        Some(ModelSource::Configured)
    ));
    let listed = models(&StandIn::default());
    assert_eq!(
        (listed[0].id.as_str(), listed[0].label.as_str()),
        ("first-sentence-1", "first-sentence-1")
    );
}

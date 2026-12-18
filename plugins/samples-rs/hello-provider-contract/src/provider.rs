//! Kotlin's `HelloProviderProvider`: Explain and Ask on one model for one reader at a time. Core has already chosen and
//! fenced the passages, checked consent and limits, and will check every draft again; this asks the model, keeps only
//! what the passages support (Kotlin's `Grounding.check` for the two drafts it makes) and never sees the library or
//! another reader.

use serde_json::{Map, Value};

use crate::text::{blank, take, trim};
use crate::wordperch::plugin::provider_types::{
    AccountModel, Answer, Branding, Citation, Disclosure, Draft, Execution, Location, Modality, ModelDiscovery,
    ModelInfo, ModelSource, ProviderDeclaration, ProviderFailure, TaskCapability, TaskRequest, TaskResult, Usage,
};

/// The model the provider runs on.
pub(crate) trait Model {
    /// The model's name as receipts show it.
    fn name(&self) -> String;
    /// Whether the model answers right now.
    fn ready(&self) -> bool;
    /// One JSON object with the fields `instructions` asks for, or an error when the model can't be reached.
    fn complete(&self, instructions: &str, passage: &str) -> Result<String, String>;
}

const TASKS: [&str; 2] = ["explain", "ask"];

/// What owners see before they turn the provider on. Keep it true: core shows it on consent screens.
pub(crate) fn declaration() -> ProviderDeclaration {
    let task = |task: &str| TaskCapability {
        task: task.into(),
        input: vec![Modality::Text],
        output: vec![Modality::Text],
        live: false,
        prose: false,
    };
    ProviderDeclaration {
        id: "hello-provider".into(),
        label: "Hello Provider".into(),
        execution: Execution::InProcess,
        destination: Location::Local,
        recipient: "local".into(),
        payer: "local".into(),
        account: AccountModel::None,
        tasks: TASKS.iter().map(|t| task(t)).collect(),
        disclosure: Disclosure {
            cost: "Free: it runs on your own server.".into(),
            data_handling: "Passages stay on your server.".into(),
            licensing: "Under the plugin's own terms.".into(),
            sign_in: None,
        },
        // Core draws the badge in its own style from these letters; a local provider has no site of its own.
        branding: Some(Branding {
            monogram: "H".into(),
            site: None,
            via: None,
        }),
        // The one model the owner configured.
        models: Some(ModelDiscovery {
            source: ModelSource::Configured,
            models: Vec::new(),
        }),
    }
}

/// The one model this provider runs, by the name core passes back as the request's model.
pub(crate) fn models(model: &impl Model) -> Vec<ModelInfo> {
    let name = model.name();
    vec![ModelInfo {
        label: take(&name, 60).to_owned(),
        id: name,
        tasks: Vec::new(),
    }]
}

fn failure(problem: &str, detail: Option<&str>) -> ProviderFailure {
    ProviderFailure {
        problem: problem.into(),
        detail: detail.map(str::to_owned),
    }
}

pub(crate) fn run(model: &impl Model, request: &TaskRequest) -> Result<TaskResult, ProviderFailure> {
    // Refuse anything undeclared before calling the model, so nothing is sent and nothing is charged.
    if !TASKS.contains(&request.task.as_str()) || request.study || request.passages.is_empty() {
        return Err(failure("unsupported", None));
    }
    if request.task == "ask" && request.question.as_deref().is_none_or(blank) {
        return Err(failure("unsupported", None));
    }
    let name = model.name();
    if request.model.as_ref().is_some_and(|wanted| *wanted != name) {
        return Err(failure("unsupported", Some("another model")));
    }
    // A model that can't answer now is sent nothing.
    if !model.ready() {
        return Err(failure("unavailable", None));
    }
    let reply = ask(model, &instructions(request), &request.passages[0])?;
    let draft = if request.task == "explain" {
        Draft::Explanation((text(&reply, "meaning"), text(&reply, "evidence")))
    } else {
        Draft::Answer(Answer {
            title: text(&reply, "answer"),
            subtitle: String::new(),
            facts: Vec::new(),
            because: text(&reply, "because"),
            citations: vec![Citation {
                passage: 0,
                label: "Where it happens".into(),
            }],
            follow_ups: Vec::new(),
        })
    };
    // A draft the passages don't support is refused here, as core would refuse it.
    Ok(TaskResult {
        draft: grounded(request, draft)?,
        usage: Usage {
            model: Some(name),
            input_units: None,
            output_units: None,
        },
    })
}

/// What the model is asked for. It sees the passage and the question, never the reader or the book.
fn instructions(request: &TaskRequest) -> String {
    if request.task == "explain" {
        "Explain the passage in plain words. Reply with JSON: meaning, and evidence copied exactly from the passage."
            .into()
    } else {
        let question = request.question.as_deref().unwrap_or("null");
        format!("Answer the question from the passage alone: {question}. Reply with JSON: answer, because.")
    }
}

fn ask(model: &impl Model, instructions: &str, passage: &str) -> Result<Map<String, Value>, ProviderFailure> {
    let reply = model
        .complete(instructions, passage)
        .map_err(|_| failure("unavailable", None))?;
    // The detail never carries the passage or the model's output.
    match serde_json::from_str(&reply) {
        Ok(Value::Object(fields)) => Ok(fields),
        _ => Err(failure("failed", Some("The model's reply was not a JSON object"))),
    }
}

/// A field's text, trimmed, as Kotlin's `jsonPrimitive.contentOrNull` reads it.
fn text(reply: &Map<String, Value>, key: &str) -> String {
    let content = match reply.get(key) {
        Some(Value::String(content)) => content.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    };
    trim(&content).to_owned()
}

/// Kotlin's `Grounding.check` for an explanation and an answer: the evidence is quoted from a passage and the meaning
/// says something; an answer has a title and keeps only citations of passages it was given.
fn grounded(request: &TaskRequest, draft: Draft) -> Result<Draft, ProviderFailure> {
    let quoted = |text: &str| !blank(text) && request.passages.iter().any(|p| p.contains(text));
    let refuse = || failure("failed", Some("ungrounded"));
    match draft {
        Draft::Explanation((meaning, evidence)) => {
            if quoted(&evidence) && !blank(&meaning) {
                Ok(Draft::Explanation((meaning, evidence)))
            } else {
                Err(refuse())
            }
        }
        Draft::Answer(mut answer) => {
            if blank(&answer.title) {
                return Err(refuse());
            }
            let given = request.passages.len();
            answer
                .citations
                .retain(|c| usize::try_from(c.passage).is_ok_and(|i| i < given) && !blank(&c.label));
            Ok(Draft::Answer(answer))
        }
    }
}

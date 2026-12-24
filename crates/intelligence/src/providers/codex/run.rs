use std::sync::Arc;
use std::time::Duration;

use wordperch_harness_api::{Launch, Loaded, OperationKind, Task, Thinking, Values};

use super::valid_passage;
use super::{
    CodexFailure, CodexProblem, INSTRUCTIONS, Inner, PROVIDER, SCHEMA, Step, failure, passage_answer, prompt, schema,
};
use crate::gate::Usage;
use crate::harness::{self, Listening};
use crate::providers::desk::Connected;
use crate::providers::formats::RouterFormat;
use crate::providers::plugged::unfenced;
use crate::providers::task::{Draft, TaskRequest, TaskResult};
use crate::providers::{Failure, Problem};

struct Asked {
    name: String,
    instructions: String,
    prompt: String,
    schema: Option<String>,
    desk: Connected,
    listening: Listening,
}

fn plain(request: &TaskRequest) -> Option<&String> {
    match request.passages.as_slice() {
        [passage] if request.task == "explain" && request.study.is_none() && valid_passage(passage) => Some(passage),
        _ => None,
    }
}

fn asked(request: &TaskRequest, format: &RouterFormat, desk: Connected, form: Thinking) -> Asked {
    let listening = Listening::thoughts(request, form);
    if let Some(passage) = plain(request) {
        return Asked {
            name: "explain".into(),
            instructions: INSTRUCTIONS.into(),
            prompt: prompt(passage),
            schema: Some(schema()),
            desk,
            listening,
        };
    }
    let instructions = format.instructions(request);
    Asked {
        name: request.task.clone(),
        prompt: format!("{instructions}\n\n{}", format.prompt(request)),
        instructions,
        schema: format.schema.as_ref().map(ToString::to_string),
        desk,
        listening,
    }
}

fn drafted(request: &TaskRequest, format: &RouterFormat, text: &str) -> Result<Draft, CodexFailure> {
    if let Some(passage) = plain(request) {
        let answer = passage_answer(text, passage)
            .ok_or_else(|| CodexFailure::new(CodexProblem::Evidence, "the answer was not grounded in the passage"))?;
        return Ok(Draft::Explanation {
            meaning: answer.meaning,
            evidence: answer.evidence,
        });
    }
    let text = if format.prose() { text } else { unfenced(text) };
    let draft = format.answered(text, "");
    draft.ok_or_else(|| CodexFailure::new(CodexProblem::Failed, "the answer has another shape"))
}

pub(super) fn arguments(launch: Option<&Launch>, values: Values<'_>) -> Result<Vec<String>, CodexFailure> {
    let filled = launch.and_then(|launch| launch.arguments(values));
    filled.ok_or_else(|| CodexFailure::new(CodexProblem::Sandbox, "ChatGPT can't be started with this choice"))
}

fn units(counted: Option<u64>) -> Option<i64> {
    counted.and_then(|counted| i64::try_from(counted).ok())
}

pub(super) fn told(failure: &wordperch_harness_api::Failure) -> CodexFailure {
    use wordperch_harness_api::Problem;
    let problem = match failure.problem {
        Problem::SignedOut => CodexProblem::SignedOut,
        Problem::Account | Problem::Credit | Problem::Quota => CodexProblem::Account,
        Problem::Cancelled => CodexProblem::Cancelled,
        Problem::OutcomeUnknown => CodexProblem::Timeout,
        Problem::NotAllowed => CodexProblem::Tool,
        Problem::Unavailable | Problem::Failed | Problem::Unsupported => CodexProblem::Failed,
    };
    let detail = failure.detail.as_deref().unwrap_or("did not answer");
    CodexFailure::new(problem, format!("ChatGPT {detail}"))
}

async fn answer(
    step: &mut Step,
    harness: &Loaded,
    arguments: &[String],
    asked: Asked,
    limit: Duration,
) -> Result<harness::Answer, CodexFailure> {
    let late = || {
        let seconds = limit.as_secs();
        CodexFailure::new(
            CodexProblem::Timeout,
            format!("ChatGPT did not answer within {seconds} seconds"),
        )
    };
    let body = async {
        step.schema.clone_from(&asked.schema);
        let program = step.launch(arguments).await?;
        let task = Task {
            name: asked.name,
            instructions: asked.instructions,
            prompt: asked.prompt,
            schema: asked.schema,
            program_version: step.containers.version.clone(),
            tools: asked.desk.tools.clone(),
            ..Task::default()
        };
        let answered = harness::answer(harness, program, task, limit, &asked.listening).await;
        answered.map_err(|failure| told(&failure))
    };
    tokio::time::timeout(limit, body).await.unwrap_or_else(|_| Err(late()))
}

impl Inner {
    pub(super) async fn run(self: Arc<Self>, mut request: TaskRequest, route: String) -> Result<TaskResult, Failure> {
        let reader = request.reader.clone();
        let picked = request.model.clone().filter(|m| *m != route);
        if picked
            .as_ref()
            .is_some_and(|p| !self.choices(&reader).iter().any(|m| m.id == *p))
        {
            return Err(Failure::new(Problem::Unsupported));
        }
        let model = picked.or_else(|| self.model.clone());
        let desk = self.hosting.desk.connect(PROVIDER, &mut request).await;
        let desk = desk.map_err(|e| failure(&CodexFailure::from(e)))?;
        let address = desk.address.clone();
        let format = RouterFormat::of(&request).ok_or(Failure::new(Problem::Unsupported))?;
        let harness = self.harness().await.map_err(|f| failure(&f))?;
        let asked = asked(&request, &format, desk, harness.thinking(OperationKind::Task));
        let answer_schema = format!("/profile/{SCHEMA}");
        let values = Values {
            model: model.as_deref(),
            schema: asked.schema.as_ref().map(|_| answer_schema.as_str()),
            tools: Some(asked.desk.server()),
            ..Values::default()
        };
        let arguments = arguments(harness.spec.task.as_ref(), values).map_err(|f| failure(&f))?;
        let stored = self
            .vault
            .reveal(&reader)
            .await
            .map_err(|reason| Failure::with(Problem::SignedOut, reason))?;
        let containers = self.pinned().await.map_err(|f| failure(&f))?.reaching(&address);
        let claim = self.claim(&reader).await?;
        let step = Step::new(Arc::clone(&self), containers, &reader, stored, claim);
        let (_stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let limit = request.patience(self.times.run);
        let ran = tokio::spawn(wordperch_signals::carry(stepped(
            step, harness, arguments, asked, limit, stopped,
        )))
        .await;
        let answer = ran.unwrap_or_else(|_| Err(CodexFailure::new(CodexProblem::Failed, "the step ended")));
        let answer = answer.map_err(|f| failure(&f))?;
        Ok(TaskResult {
            draft: drafted(&request, &format, &answer.text).map_err(|f| failure(&f))?,
            usage: Usage {
                model,
                input_units: units(answer.usage.input_units),
                output_units: units(answer.usage.output_units),
                reference: answer.reference,
                ..Usage::default()
            },
        })
    }
}

async fn stepped(
    mut step: Step,
    harness: Arc<Loaded>,
    arguments: Vec<String>,
    asked: Asked,
    limit: Duration,
    stopped: tokio::sync::oneshot::Receiver<()>,
) -> Result<harness::Answer, CodexFailure> {
    let answer = tokio::select! {
        answer = answer(&mut step, &harness, &arguments, asked, limit) => answer,
        _ = stopped => Err(CodexFailure::new(CodexProblem::Cancelled, "stopped")),
    };
    let ended = matches!(
        &answer,
        Err(CodexFailure {
            problem: CodexProblem::Cancelled | CodexProblem::Timeout,
            ..
        })
    );
    if let Err(problem) = &answer {
        step.refused(problem).await;
    }
    step.close(ended).await;
    answer
}

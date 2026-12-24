use std::time::Duration;

use tokio::time::Instant;
use wordperch_harness_api::{
    AccountState, Allowance, Failure, Input, Loaded, Model, Operation, Outcome, Output, Problem, Task, Usage,
};

use super::pace::Pacing;
use super::{Program, Running};
use wordperch_providers_api::why::note;

const MOST_OUTPUT: usize = 4 << 20;
const LOOK: Duration = Duration::from_millis(200);

pub trait Listener: Send + Sync {
    fn answer(&self, _text: &str) {}
    fn reasoning(&self, _text: &str, _last: bool) {}
    fn stopped(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Quiet;

impl Listener for Quiet {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub usage: Usage,
    pub allowance: Option<Allowance>,
    pub reference: Option<String>,
    pub account: Option<AccountState>,
    pub models: Vec<Model>,
}

pub async fn answer(
    loaded: &Loaded,
    program: Program,
    task: Task,
    limit: Duration,
    listener: &dyn Listener,
) -> Result<Answer, Failure> {
    let answered = run(loaded, program, Operation::Task(task), limit, listener).await;
    if let Err(failure) = &answered
        && failure.problem != Problem::Cancelled
    {
        let detail = failure.detail.as_deref().unwrap_or_default();
        tracing::warn!(program = loaded.spec.program, problem = ?failure.problem, detail, "an answer ended early");
    }
    answered
}

pub async fn account(loaded: &Loaded, program: Program, limit: Duration) -> Result<AccountState, Failure> {
    let told = run(loaded, program, Operation::Account, limit, &Quiet).await?;
    let silent = || Failure::new(Problem::Account, "did not say which account is signed in");
    told.account.ok_or_else(silent)
}

pub async fn listed(loaded: &Loaded, program: Program, limit: Duration) -> Result<Vec<Model>, Failure> {
    run(loaded, program, Operation::Models(None), limit, &Quiet)
        .await
        .map(|told| told.models)
}

async fn run(
    loaded: &Loaded,
    program: Program,
    operation: Operation,
    limit: Duration,
    listener: &dyn Listener,
) -> Result<Answer, Failure> {
    let begun = Instant::now();
    let until = begun + limit;
    let allowed = match &operation {
        Operation::Task(task) => Some(task.tools.names.clone()),
        Operation::Account | Operation::Models(_) | Operation::Conversation(_) => None,
    };
    let mut pacing = Pacing::begin(begun, allowed.is_some());
    let ran = async {
        let (mut running, outputs) = Running::start(loaded, program, operation).await?;
        let heard = heard((&mut running, outputs), allowed, until, (listener, &mut pacing)).await;
        heard.map_err(|failure| running.saw(failure))
    };
    ran.await.inspect_err(note)
}

async fn heard(
    (running, mut outputs): (&mut Running, Vec<Output>),
    allowed: Option<Vec<String>>,
    until: Instant,
    (listener, pacing): (&dyn Listener, &mut Pacing),
) -> Result<Answer, Failure> {
    let mut answer = Answer::default();
    let mut size = 0usize;
    loop {
        for output in outputs {
            match output {
                Output::Ended(Outcome::Finished(_)) if allowed.is_some() && !running.delivered() => {
                    return Err(Failure::new(
                        Problem::NotAllowed,
                        "answered without the whole conversation",
                    ));
                }
                Output::Ended(Outcome::Finished(text)) => {
                    answer.text = text;
                    answer.allowance = running.allowance();
                    return Ok(answer);
                }
                Output::Ended(Outcome::Failed(failure)) => return Err(failure),
                Output::Answer { text, last: false, .. } => listener.answer(&text),
                Output::Reasoning { text, last } => listener.reasoning(&text, last),
                Output::Reference(id) => answer.reference = Some(id),
                Output::Usage(counted) => answer.usage = counted,
                Output::Account(state) => answer.account = Some(state),
                Output::Models(models) => answer.models = models,
                Output::UsedTool(name) if !allowed.iter().flatten().any(|known| *known == name) => {
                    return Err(Failure::new(Problem::NotAllowed, "used a tool that isn't WordPerch's"));
                }
                Output::UsedTool(_)
                | Output::Write(_)
                | Output::CloseInput
                | Output::Answer { .. }
                | Output::Started(_)
                | Output::Heard { .. }
                | Output::Audio { .. }
                | Output::Proposed { .. }
                | Output::Called { .. }
                | Output::Work { .. }
                | Output::Question(_) => {}
            }
        }
        let input = next(running, until, listener).await?;
        if let Input::Line(line) = &input {
            pacing.heard(running.delivered());
            size = size.saturating_add(line.len());
            if size > MOST_OUTPUT {
                return Err(Failure::new(Problem::Failed, "wrote too much"));
            }
        }
        outputs = running.feed(input).await;
        pacing.answered(running.delivered(), &outputs);
    }
}

async fn next(running: &mut Running, until: Instant, listener: &dyn Listener) -> Result<Input, Failure> {
    loop {
        if listener.stopped() {
            running.feed(Input::Stop).await;
            return Err(Failure::new(Problem::Cancelled, "was stopped"));
        }
        if Instant::now() >= until {
            return Err(Failure::new(Problem::OutcomeUnknown, "did not answer in time"));
        }
        let look = until.min(Instant::now() + LOOK);
        if let Ok(heard) = tokio::time::timeout_at(look, running.heard()).await {
            return heard;
        }
    }
}

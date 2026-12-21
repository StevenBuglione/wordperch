use std::time::Duration;

use tokio::time::Instant;
use wordperch_harness_api::{Failure, Input, Loaded, Operation, Outcome, Output, Problem, Task, Usage};

use super::{Program, Running};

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
    pub reference: Option<String>,
}

pub async fn answer(
    loaded: &Loaded,
    program: Program,
    task: Task,
    limit: Duration,
    listener: &dyn Listener,
) -> Result<Answer, Failure> {
    let until = Instant::now() + limit;
    let (mut running, mut outputs) = Running::start(loaded, program, Operation::Task(task)).await?;
    let mut answer = Answer::default();
    let mut size = 0usize;
    loop {
        for output in outputs {
            match output {
                Output::Ended(Outcome::Finished(text)) => {
                    answer.text = text;
                    return Ok(answer);
                }
                Output::Ended(Outcome::Failed(failure)) => return Err(failure),
                Output::Answer { text, .. } => listener.answer(&text),
                Output::Reasoning { text, last } => listener.reasoning(&text, last),
                Output::Reference(id) => answer.reference = Some(id),
                Output::Usage(counted) => answer.usage = counted,
                Output::ToolCall { .. } => {
                    return Err(Failure::new(
                        Problem::NotAllowed,
                        "asked for a tool this task doesn't allow",
                    ));
                }
                Output::Write(_)
                | Output::CloseInput
                | Output::Started(_)
                | Output::Heard { .. }
                | Output::Audio { .. }
                | Output::Proposed { .. }
                | Output::Account(_)
                | Output::Models(_) => {}
            }
        }
        let input = next(&mut running, until, listener).await?;
        if let Input::Line(line) = &input {
            size = size.saturating_add(line.len());
            if size > MOST_OUTPUT {
                return Err(Failure::new(Problem::Failed, "wrote too much"));
            }
        }
        outputs = running.feed(input).await;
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

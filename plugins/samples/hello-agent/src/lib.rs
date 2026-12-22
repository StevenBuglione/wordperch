use serde::{Deserialize, Serialize};
use wordperch_harness::{Failure, Input, Operation, OperationKind, Problem, REVISION, Replies, Support, Translator};

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Request<'a> {
    Ask { instructions: &'a str, prompt: &'a str },
    Stop,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Event {
    Piece { text: String },
    Done,
    Error { reason: String },
}

#[derive(Default)]
struct HelloAgent {
    answer: String,
    stopping: bool,
}

fn send(request: &Request<'_>, replies: &mut Replies) {
    match serde_json::to_value(request) {
        Ok(message) => replies.send(&message),
        Err(_) => replies.fail(Problem::Failed.because("couldn't be asked")),
    }
}

impl Translator for HelloAgent {
    fn support() -> Support {
        Support {
            revision: REVISION,
            operations: vec![OperationKind::Task],
            tasks: vec!["ask".into()],
            streaming: true,
            reasoning: false,
            chooses_model: false,
            images: false,
            tools: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        let Operation::Task(task) = operation else {
            return Err(Problem::Unsupported.because("only answers questions"));
        };
        let ask = Request::Ask {
            instructions: &task.instructions,
            prompt: &task.prompt,
        };
        send(&ask, replies);
        Ok(Self::default())
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) => {
                if let Ok(event) = serde_json::from_str(&line) {
                    self.event(event, replies);
                }
            }
            Input::Stop => {
                self.stopping = true;
                send(&Request::Stop, replies);
            }
            Input::Exited(_) if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Input::Exited(_) => replies.fail(Problem::Failed.because("ended before its answer")),
            Input::Audio(_) | Input::Text(_) | Input::Interrupt | Input::ToolResult(_) => {}
        }
    }
}

impl HelloAgent {
    fn event(&mut self, event: Event, replies: &mut Replies) {
        match event {
            Event::Piece { text } => {
                self.answer.push_str(&text);
                replies.answer(1, text, false);
            }
            Event::Done => replies.finish(std::mem::take(&mut self.answer)),
            Event::Error { .. } if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Event::Error { reason } if reason == "busy" => replies.fail(Problem::Quota.because("is busy")),
            Event::Error { .. } => replies.fail(Problem::Failed.because("reported a problem")),
        }
    }
}

wordperch_harness::translator!(HelloAgent);

#[cfg(test)]
#[expect(dead_code, reason = "the tests use the program's answers, not its main function")]
#[path = "../examples/hello-agent.rs"]
mod program;

#[cfg(test)]
mod tests {
    use wordperch_harness::contract::{Said, StandIn};

    use super::{HelloAgent, program};

    struct Program;

    impl StandIn for Program {
        fn start(arguments: &[String]) -> (Self, Said) {
            assert_eq!(arguments, ["answer"]);
            (Self, Said::default())
        }

        fn read(&mut self, line: &str) -> Said {
            program::answered(line).into_iter().fold(Said::default(), Said::line)
        }
    }

    wordperch_harness::agent_harness_contract!(HelloAgent, Program, include_str!("../plugin.json"));
}

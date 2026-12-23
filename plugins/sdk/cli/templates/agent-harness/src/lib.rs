use serde::{Deserialize, Serialize};
use wordperch_harness::{
    Failure, Input, Operation, OperationKind, Problem, REVISION, Replies, Support, Tools, Translator,
};

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Request<'a> {
    Ask {
        instructions: &'a str,
        prompt: &'a str,
        tools: Server<'a>,
    },
    Stop,
}

#[derive(Serialize)]
struct Server<'a> {
    url: &'a str,
    token: &'a str,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Event {
    Piece { text: String },
    Tool { name: String },
    Done,
    Error { reason: String },
}

struct __Name__ {
    tools: Tools,
    answer: String,
    stopping: bool,
}

fn send(request: &Request<'_>, replies: &mut Replies) {
    match serde_json::to_value(request) {
        Ok(message) => replies.send(&message),
        Err(_) => replies.fail(Problem::Failed.because("couldn't be asked")),
    }
}

impl Translator for __Name__ {
    fn support() -> Support {
        Support {
            revision: REVISION,
            operations: vec![OperationKind::Task],
            tasks: vec!["ask".into()],
            streaming: true,
            reasoning: false,
            chooses_model: false,
            images: false,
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
            tools: Server {
                url: &task.tools.url,
                token: &task.tools.token,
            },
        };
        send(&ask, replies);
        Ok(Self {
            tools: task.tools,
            answer: String::new(),
            stopping: false,
        })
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
            Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt => {}
        }
    }
}

impl __Name__ {
    fn event(&mut self, event: Event, replies: &mut Replies) {
        match event {
            Event::Error { .. } if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            _ if self.stopping => {}
            Event::Piece { text } => {
                self.answer.push_str(&text);
                replies.answer(1, text, false);
            }
            Event::Tool { name } => match self.tools.known(&name) {
                Some(tool) => replies.used_tool(tool),
                None => replies.fail(Problem::NotAllowed.because("used a tool that isn't WordPerch's")),
            },
            Event::Done => replies.finish(std::mem::take(&mut self.answer)),
            Event::Error { reason } if reason == "busy" => replies.fail(Problem::Quota.because("is busy")),
            Event::Error { .. } => replies.fail(Problem::Failed.because("reported a problem")),
        }
    }
}

wordperch_harness::translator!(__Name__);

#[cfg(test)]
mod stand_in;

#[cfg(test)]
mod tests {
    use super::{__Name__ as Mine, stand_in::Program};

    wordperch_harness::agent_harness_contract!(Mine, Program, include_str!("../plugin.json"));
}

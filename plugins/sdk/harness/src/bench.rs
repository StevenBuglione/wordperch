use serde_json::Value;

use crate::{
    Failure, Guard, HarnessSpec, Input, Operation, Outcome, Output, Protocol, Support, Translator, translator,
};

#[derive(Debug)]
pub struct Bench<T> {
    session: Option<T>,
    guard: Guard,
    pub written: Vec<Value>,
    pub refused: Vec<String>,
    pub outputs: Vec<Output>,
}

impl<T: Translator> Bench<T> {
    pub fn open(spec: &HarnessSpec, operation: Operation) -> Self {
        let (launch, prompt) = match &operation {
            Operation::Task(task) => (spec.task.as_ref(), task.prompt.clone()),
            Operation::Conversation(_) => (spec.conversation.as_ref(), String::new()),
            Operation::Account => (spec.account.as_ref(), String::new()),
            Operation::Models(_) => (spec.listing(), String::new()),
        };
        let protocol = launch.map_or(Protocol::Nothing, |launch| launch.protocol.clone());
        Self::with(protocol, prompt, operation)
    }

    pub fn with(protocol: Protocol, prompt: String, operation: Operation) -> Self {
        let guard = Guard::new(protocol, prompt);
        let guard = match &operation {
            Operation::Task(task) => guard
                .with_tools(&task.tools.url, &task.tools.token)
                .offering(&task.tools.server, &task.tools.names),
            Operation::Conversation(talk) => guard
                .with_tools(&talk.tools.url, &talk.tools.token)
                .with_functions(talk.functions.iter().map(|tool| tool.parameters.as_str())),
            Operation::Account | Operation::Models(_) => guard,
        };
        let mut bench = Self {
            session: None,
            guard,
            written: Vec::new(),
            refused: Vec::new(),
            outputs: Vec::new(),
        };
        let outputs = translator::open(&mut bench.session, operation);
        bench.keep(outputs);
        bench
    }

    pub fn support() -> Support {
        translator::describe::<T>()
    }

    pub fn handle(&mut self, input: Input) {
        if let Input::Line(line) = &input {
            self.guard.heard(line);
        }
        let outputs = translator::handle(&mut self.session, input);
        self.keep(outputs);
    }

    pub fn line(&mut self, message: &Value) {
        self.handle(Input::Line(message.to_string()));
    }

    fn keep(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            if let Output::Write(text) = &output {
                match self.guard.allowed(text) {
                    Some(sent) => self.written.extend(sent.lines().map(message)),
                    None => self.refused.push(text.clone()),
                }
            } else {
                self.outputs.push(output);
            }
        }
    }

    pub const fn delivered(&self) -> bool {
        self.guard.delivered()
    }

    pub const fn is_open(&self) -> bool {
        self.session.is_some()
    }

    pub fn methods(&self) -> Vec<&str> {
        self.written
            .iter()
            .filter_map(|line| line.get("method")?.as_str())
            .collect()
    }

    pub fn ending(&self) -> Option<Result<&str, &Failure>> {
        self.outputs.iter().find_map(|output| {
            if let Output::Ended(outcome) = output {
                Some(match outcome {
                    Outcome::Finished(text) => Ok(text.as_str()),
                    Outcome::Failed(failure) => Err(failure),
                })
            } else {
                None
            }
        })
    }
}

fn message(line: &str) -> Value {
    serde_json::from_str(line).unwrap_or_else(|_| Value::String(line.to_owned()))
}

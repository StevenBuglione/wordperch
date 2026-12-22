use serde_json::{Map, Value};
use wordperch_harness::{Input, Output, Problem, Replies, Task, Usage};

use crate::refusal;

const EVENTS: [&str; 8] = [
    "thread.started",
    "turn.started",
    "turn.completed",
    "turn.failed",
    "item.started",
    "item.updated",
    "item.completed",
    "error",
];

type Wrong = (Problem, &'static str);

#[derive(Debug, Default)]
pub(crate) struct Exec {
    message: Option<String>,
    usage: Option<Usage>,
    reported: Option<Wrong>,
    stopping: bool,
}

fn text<'a>(fields: Option<&'a Map<String, Value>>, name: &str) -> Option<&'a str> {
    fields?.get(name)?.as_str()
}

fn units(usage: &Map<String, Value>, name: &str) -> Option<u64> {
    usage.get(name)?.as_u64()
}

fn thread(event: &Map<String, Value>) -> Option<&str> {
    let known = |id: &&str| {
        (1..=120).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    };
    text(Some(event), "thread_id").filter(known)
}

impl Exec {
    pub(crate) fn open(task: Task, replies: &mut Replies) -> Self {
        replies.write(task.prompt);
        replies.push(Output::CloseInput);
        Self::default()
    }

    pub(crate) fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) if line.trim().is_empty() => {}
            Input::Line(line) => {
                if let Err((problem, detail)) = self.line(&line, replies) {
                    replies.fail(problem.because(detail));
                }
            }
            Input::Exited(_) if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Input::Exited(_) => match (self.usage.take(), self.message.take()) {
                (Some(usage), Some(message)) => {
                    replies.push(Output::Usage(usage));
                    replies.finish(message);
                }
                _ => {
                    let unfinished = (Problem::Failed, "did not finish its answer");
                    let (problem, detail) = self.reported.take().unwrap_or(unfinished);
                    replies.fail(problem.because(detail));
                }
            },
            Input::Stop => {
                self.stopping = true;
                replies.push(Output::CloseInput);
            }
            Input::Audio(_) | Input::Text(_) | Input::Interrupt | Input::ToolResult(_) => {}
        }
    }

    fn line(&mut self, line: &str, replies: &mut Replies) -> Result<(), Wrong> {
        let Ok(Value::Object(event)) = serde_json::from_str::<Value>(line) else {
            return Err((Problem::Failed, "printed a line that is not an event"));
        };
        let kind = text(Some(&event), "type").unwrap_or_default();
        if !EVENTS.contains(&kind) {
            return Err((Problem::Failed, "printed an unexpected event"));
        }
        match kind {
            "thread.started" => {
                if let Some(id) = thread(&event) {
                    replies.push(Output::Reference(id.to_owned()));
                }
            }
            "turn.started" => {}
            "turn.failed" => {
                let error = event.get("error").and_then(Value::as_object);
                return Err(refusal::classify(text(error, "message").unwrap_or_default()));
            }
            "error" => self.report(text(Some(&event), "message")),
            "turn.completed" => {
                self.usage = event.get("usage").and_then(Value::as_object).map(|usage| Usage {
                    model: None,
                    input_units: units(usage, "input_tokens"),
                    output_units: units(usage, "output_tokens"),
                });
            }
            _ => self.item(kind, &event)?,
        }
        Ok(())
    }

    fn report(&mut self, message: Option<&str>) {
        let told = refusal::classify(message.unwrap_or_default());
        if told.0 != Problem::Failed || self.reported.is_none() {
            self.reported = Some(told);
        }
    }

    fn item(&mut self, kind: &str, event: &Map<String, Value>) -> Result<(), Wrong> {
        let item = event.get("item").and_then(Value::as_object);
        if item.is_none() {
            return Err((Problem::Failed, "sent an item without a body"));
        }
        match text(item, "type").or_else(|| text(item, "item_type")) {
            Some("error") => {
                self.report(text(item, "message"));
                Ok(())
            }
            Some("agent_message") => {
                if kind == "item.completed" {
                    self.message = text(item, "text").map(str::to_owned);
                }
                Ok(())
            }
            Some("reasoning" | "todo_list") => Ok(()),
            _ => Err((Problem::NotAllowed, "used something other than a reply")),
        }
    }
}

#[cfg(test)]
mod tests;

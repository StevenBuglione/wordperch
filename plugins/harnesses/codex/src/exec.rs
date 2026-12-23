use serde_json::{Map, Value};
use wordperch_harness::{Input, Output, Problem, Replies, Task, Tools, Usage};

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
    tools: Option<Tools>,
    calls: Vec<String>,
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
        Self {
            tools: Some(task.tools),
            ..Self::default()
        }
    }

    pub(crate) fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) if self.stopping || line.trim().is_empty() => {}
            Input::Line(line) => {
                if let Err((problem, detail)) = self.line(&line, replies) {
                    replies.fail(problem.because(detail));
                }
            }
            Input::Exited(_) if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Input::Exited(_) => self.exited(replies),
            Input::Stop => {
                self.stopping = true;
                replies.push(Output::CloseInput);
            }
            Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt => {}
        }
    }

    fn exited(&mut self, replies: &mut Replies) {
        if let (Some(usage), Some(message)) = (self.usage.take(), self.message.take()) {
            replies.push(Output::Usage(usage));
            replies.finish(message);
        } else {
            let unfinished = (Problem::Failed, "did not finish its answer");
            let (problem, detail) = self.reported.take().unwrap_or(unfinished);
            replies.fail(problem.because(detail));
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
            _ => self.item(kind, &event, replies)?,
        }
        Ok(())
    }

    fn report(&mut self, message: Option<&str>) {
        let told = refusal::classify(message.unwrap_or_default());
        if told.0 != Problem::Failed || self.reported.is_none() {
            self.reported = Some(told);
        }
    }

    fn item(&mut self, kind: &str, event: &Map<String, Value>, replies: &mut Replies) -> Result<(), Wrong> {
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
            Some("mcp_tool_call") => self.tool(item, replies),
            Some("reasoning") => {
                let words = text(item, "text").unwrap_or_default();
                if kind == "item.completed" && !words.trim().is_empty() {
                    replies.reasoning(words, true);
                }
                Ok(())
            }
            Some("todo_list") => Ok(()),
            _ => Err((Problem::NotAllowed, "used something other than a reply")),
        }
    }

    fn tool(&mut self, item: Option<&Map<String, Value>>, replies: &mut Replies) -> Result<(), Wrong> {
        let foreign = (Problem::NotAllowed, "used a tool that isn't WordPerch's");
        let tools = self.tools.as_ref().ok_or(foreign)?;
        let ours = text(item, "server") == Some(tools.server.as_str());
        let name = text(item, "tool").and_then(|name| tools.known(name));
        let name = name.filter(|_| ours).ok_or(foreign)?;
        let call = text(item, "id").unwrap_or_default();
        if !self.calls.iter().any(|known| known == call) {
            replies.used_tool(name);
            self.calls.push(call.to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use serde_json::{Map, Value};
use wordperch_harness::{Input, Output, Problem, Replies, Task, Tools, Usage, form};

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

const SCRIPT: &str = "exec";
const SCRIPT_WAIT: &str = "wait";
const OTHER_TOOLS: [&str; 11] = [
    "apply_patch",
    "image_generation",
    "list_mcp_resource_templates",
    "list_mcp_resources",
    "local_shell",
    "read_mcp_resource",
    "request_user_input",
    "sleep",
    "tool_search",
    "update_plan",
    "view_image",
];

type Wrong = (Problem, Cow<'static, str>);

#[derive(Debug, Default)]
pub(crate) struct Exec {
    tools: Option<Tools>,
    calls: Vec<String>,
    scripts: Vec<String>,
    scripted: bool,
    message: Option<String>,
    usage: Option<Usage>,
    reported: Option<Wrong>,
    stopping: bool,
}

fn text<'a>(fields: Option<&'a Map<String, Value>>, name: &str) -> Option<&'a str> {
    fields?.get(name)?.as_str()
}

fn wrong(problem: Problem, why: &'static str) -> Wrong {
    (problem, why.into())
}

fn unknown(names: &[&str]) -> Wrong {
    let why = format!("used something other than a reply: {}", form(names));
    (Problem::NotAllowed, why.into())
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
            let unfinished = wrong(Problem::Failed, "did not finish its answer");
            let (problem, detail) = self.reported.take().unwrap_or(unfinished);
            replies.fail(problem.because(detail));
        }
    }

    fn line(&mut self, line: &str, replies: &mut Replies) -> Result<(), Wrong> {
        let Ok(Value::Object(event)) = serde_json::from_str::<Value>(line) else {
            return Err(wrong(Problem::Failed, "printed a line that is not an event"));
        };
        let kind = text(Some(&event), "type").unwrap_or_default();
        if !EVENTS.contains(&kind) {
            let why = format!("printed an unexpected event: {}", form(&[kind]));
            return Err((Problem::Failed, why.into()));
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
                let (problem, why) = refusal::classify(text(error, "message").unwrap_or_default());
                return Err(wrong(problem, why));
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
        let (problem, why) = refusal::classify(message.unwrap_or_default());
        if problem != Problem::Failed || self.reported.is_none() {
            self.reported = Some(wrong(problem, why));
        }
    }

    fn item(&mut self, kind: &str, event: &Map<String, Value>, replies: &mut Replies) -> Result<(), Wrong> {
        let item = event.get("item").and_then(Value::as_object);
        if item.is_none() {
            return Err(wrong(Problem::Failed, "sent an item without a body"));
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
            Some("tool_call") => self.script(kind, item),
            Some("reasoning") => {
                let words = text(item, "text").unwrap_or_default();
                if kind == "item.completed" && !words.trim().is_empty() {
                    replies.reasoning(words, true);
                }
                Ok(())
            }
            Some("todo_list") => Ok(()),
            other => Err(unknown(&[other.unwrap_or_default()])),
        }
    }

    fn script(&mut self, kind: &str, item: Option<&Map<String, Value>>) -> Result<(), Wrong> {
        let tool = text(item, "tool").unwrap_or_default();
        let id = text(item, "id").filter(|id| !id.is_empty());
        let running = id.and_then(|id| self.scripts.iter().position(|known| known == id));
        match (kind, tool, id, running) {
            ("item.started", SCRIPT, Some(id), None) => {
                self.scripts.push(id.to_owned());
                self.scripted = true;
                Ok(())
            }
            ("item.completed", SCRIPT, _, Some(at)) => {
                self.scripts.remove(at);
                Ok(())
            }
            ("item.completed", SCRIPT_WAIT, Some(_), None) if self.scripted => Ok(()),
            _ => {
                let named = [SCRIPT, SCRIPT_WAIT]
                    .iter()
                    .chain(&OTHER_TOOLS)
                    .find(|known| **known == tool);
                Err(unknown(&["tool_call", named.copied().unwrap_or("another")]))
            }
        }
    }

    fn tool(&mut self, item: Option<&Map<String, Value>>, replies: &mut Replies) -> Result<(), Wrong> {
        let foreign = || wrong(Problem::NotAllowed, "used a tool that isn't WordPerch's");
        let tools = self.tools.as_ref().ok_or_else(foreign)?;
        let ours = text(item, "server") == Some(tools.server.as_str());
        let name = text(item, "tool").and_then(|name| tools.known(name));
        let name = name.filter(|_| ours).ok_or_else(foreign)?;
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

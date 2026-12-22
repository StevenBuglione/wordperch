use serde_json::{Map, Value};
use wordperch_harness::{Problem, Replies};

const WORK: &str = "/work";
const TOOL: &str = "StructuredOutput";
const EXTRAS: [&str; 6] = ["hook", "tool", "plugin", "mcp", "file", "permission"];

type Object = Map<String, Value>;
type Wrong = (Problem, &'static str);

const OPEN: Wrong = (Problem::NotAllowed, "started with more than WordPerch allows");
const UNREADABLE: Wrong = (Problem::Failed, "sent an answer WordPerch can't read");
const MODEL: Wrong = (Problem::Failed, "answered with another model");
const SIGNED_OUT: Wrong = (Problem::SignedOut, "is signed out");

#[derive(Debug, Default)]
pub(crate) struct Events {
    version: String,
    model: Option<String>,
    session: Option<String>,
    answering: Option<String>,
    structured: Vec<String>,
    answer: Option<String>,
}

fn text<'a>(event: &'a Object, name: &str) -> Option<&'a str> {
    event.get(name).and_then(Value::as_str)
}

fn message(event: &Object) -> Result<&Object, Wrong> {
    event.get("message").and_then(Value::as_object).ok_or(UNREADABLE)
}

fn parts(message: &Object) -> Result<Vec<&Object>, Wrong> {
    match message.get("content") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) => list.iter().map(|part| part.as_object().ok_or(UNREADABLE)).collect(),
        Some(_) => Err(UNREADABLE),
    }
}

impl Events {
    pub(crate) fn new(version: String, model: Option<String>) -> Self {
        Self {
            version,
            model,
            ..Self::default()
        }
    }

    pub(crate) fn line(&mut self, line: &str, replies: &mut Replies) {
        if line.trim().is_empty() {
            return;
        }
        let event = serde_json::from_str::<Object>(line).map_err(|_| UNREADABLE);
        if let Err((problem, detail)) = event.and_then(|event| self.event(&event)) {
            replies.fail(problem.because(detail));
        }
    }

    pub(crate) fn exited(&mut self, replies: &mut Replies) {
        if let Some(answer) = self.answer.take() {
            replies.finish(answer);
        } else {
            replies.fail(Problem::Failed.because("did not finish its answer"));
        }
    }

    fn event(&mut self, event: &Object) -> Result<(), Wrong> {
        if self.answer.is_some() {
            return Err(UNREADABLE);
        }
        let kind = text(event, "type");
        if kind != Some("system") {
            let session = self.session.as_deref().ok_or(OPEN)?;
            if text(event, "session_id") != Some(session) {
                return Err(UNREADABLE);
            }
        }
        match kind {
            Some("system") => self.system(event),
            Some("assistant") => self.assistant(message(event)?),
            Some("user") => self.acknowledged(message(event)?),
            Some("rate_limit_event") => Ok(()),
            Some("result") => {
                self.answer = Some(result(event)?);
                Ok(())
            }
            _ => Err(OPEN),
        }
    }

    fn system(&mut self, event: &Object) -> Result<(), Wrong> {
        match text(event, "subtype") {
            Some("init") => self.started(event),
            Some(other) if !EXTRAS.iter().any(|extra| other.contains(extra)) => Ok(()),
            _ => Err(OPEN),
        }
    }

    fn started(&mut self, event: &Object) -> Result<(), Wrong> {
        if self.session.is_some() {
            return Err(UNREADABLE);
        }
        if !isolated(event, &self.version) {
            return Err(OPEN);
        }
        let session = text(event, "session_id").filter(|id| !id.trim().is_empty());
        self.session = Some(session.ok_or(UNREADABLE)?.to_owned());
        let wanted = self.model.as_deref().unwrap_or_default();
        let wanted = wanted.split('[').next().unwrap_or_default();
        let answering = text(event, "model").filter(|id| id.starts_with("claude-") && id.contains(wanted));
        self.answering = Some(answering.ok_or(MODEL)?.to_owned());
        Ok(())
    }

    fn assistant(&mut self, message: &Object) -> Result<(), Wrong> {
        let model = text(message, "model");
        if model == Some("<synthetic>") {
            return Err(SIGNED_OUT);
        }
        if model != self.answering.as_deref() {
            return Err(MODEL);
        }
        for part in parts(message)? {
            match text(part, "type") {
                Some("text" | "thinking" | "redacted_thinking") => {}
                Some("tool_use") if text(part, "name") == Some(TOOL) => {
                    self.structured.push(text(part, "id").ok_or(UNREADABLE)?.to_owned());
                }
                _ => return Err(OPEN),
            }
        }
        Ok(())
    }

    fn acknowledged(&self, message: &Object) -> Result<(), Wrong> {
        let parts = parts(message)?;
        let known = |part: &&Object| {
            text(part, "type") == Some("tool_result")
                && text(part, "tool_use_id").is_some_and(|id| self.structured.iter().any(|known| known == id))
        };
        if parts.is_empty() || !parts.iter().all(known) {
            return Err(OPEN);
        }
        Ok(())
    }
}

fn empty(event: &Object, name: &str) -> bool {
    event.get(name).and_then(Value::as_array).is_some_and(Vec::is_empty)
}

fn result(event: &Object) -> Result<String, Wrong> {
    if text(event, "subtype") != Some("success") || event.get("is_error") != Some(&Value::Bool(false)) {
        return Err(UNREADABLE);
    }
    if event.contains_key("permission_denials") && !empty(event, "permission_denials") {
        return Err(OPEN);
    }
    let output = event.get("structured_output").filter(|output| output.is_object());
    output.map(Value::to_string).ok_or(UNREADABLE)
}

fn isolated(init: &Object, version: &str) -> bool {
    let is = |name: &str, wanted: &str| text(init, name) == Some(wanted);
    let only_answers = init
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|tools| tools.as_slice() == [TOOL]);
    let built_in = |plugin: &Value| plugin.get("path").and_then(Value::as_str) == Some("builtin");
    let plugins = init.get("plugins").is_none_or(|plugins| {
        let plugins = plugins.as_array();
        plugins.is_some_and(|plugins| plugins.iter().all(built_in))
    });
    let directories = init.get("additional_directories").is_none_or(Value::is_null);
    is("claude_code_version", version)
        && only_answers
        && ["slash_commands", "skills", "mcp_servers"]
            .iter()
            .all(|name| empty(init, name))
        && is("apiKeySource", "none")
        && is("permissionMode", "dontAsk")
        && is("cwd", WORK)
        && (directories || empty(init, "additional_directories"))
        && plugins
}

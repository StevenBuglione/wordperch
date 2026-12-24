use std::borrow::Cow;

use serde_json::{Map, Value};
use wordperch_harness::{Problem, Replies, Tools, form};

use crate::plan;

const WORK: &str = "/work";
const TOOL: &str = "StructuredOutput";
const EXTRAS: [&str; 5] = ["hook", "tool", "plugin", "file", "permission"];

type Object = Map<String, Value>;
type Wrong = (Problem, Cow<'static, str>);

const EARLY: Wrong = (
    Problem::NotAllowed,
    Cow::Borrowed("sent something before it said how it started"),
);
const DENIED: Wrong = (
    Problem::NotAllowed,
    Cow::Borrowed("tried something WordPerch doesn't allow"),
);
const FOREIGN: Wrong = (Problem::NotAllowed, Cow::Borrowed("used a tool that isn't WordPerch's"));
const UNREADABLE: Wrong = (Problem::Failed, Cow::Borrowed("sent an answer WordPerch can't read"));
const MODEL: Wrong = (Problem::Failed, Cow::Borrowed("answered with another model"));
const SIGNED_OUT: Wrong = (Problem::SignedOut, Cow::Borrowed("is signed out"));
const ACCOUNT: Wrong = (Problem::Account, Cow::Borrowed("can't use this account"));
const LIMIT: Wrong = (Problem::Quota, Cow::Borrowed("reached your plan's limit"));
const BUSY: Wrong = (Problem::Failed, Cow::Borrowed("is overloaded"));
const REFUSED: Wrong = (Problem::Failed, Cow::Borrowed("refused the request"));

#[derive(Debug)]
pub(crate) struct Events {
    tools: Tools,
    version: String,
    model: Option<String>,
    session: Option<String>,
    answering: Option<String>,
    calls: Vec<String>,
    answer: Option<String>,
    streams: bool,
    thinking: bool,
}

fn text<'a>(event: &'a Object, name: &str) -> Option<&'a str> {
    event.get(name).and_then(Value::as_str)
}

fn unknown(names: &[&str]) -> Wrong {
    let why = format!("sent something WordPerch doesn't know: {}", form(names));
    (Problem::NotAllowed, why.into())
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
    pub(crate) fn new(version: String, model: Option<String>, tools: Tools) -> Self {
        Self {
            tools,
            version,
            model,
            session: None,
            answering: None,
            calls: Vec::new(),
            answer: None,
            streams: false,
            thinking: false,
        }
    }

    pub(crate) fn line(&mut self, line: &str, replies: &mut Replies) {
        if line.trim().is_empty() {
            return;
        }
        let event = serde_json::from_str::<Object>(line).map_err(|_| UNREADABLE);
        if let Err((problem, detail)) = event.and_then(|event| self.event(&event, replies)) {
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

    fn event(&mut self, event: &Object, replies: &mut Replies) -> Result<(), Wrong> {
        let kind = text(event, "type");
        if self.answer.is_some() && !matches!(kind, Some("system" | "rate_limit_event")) {
            return Err(UNREADABLE);
        }
        if kind != Some("system") {
            let session = self.session.as_deref().ok_or(EARLY)?;
            if text(event, "session_id") != Some(session) {
                return Err(UNREADABLE);
            }
        }
        match kind {
            Some("system") => self.system(event),
            Some("assistant") if text(message(event)?, "model") == Some("<synthetic>") => Err(refusal(event)),
            Some("assistant") => self.assistant(message(event)?, replies),
            Some("stream_event") => {
                self.streamed(event, replies);
                Ok(())
            }
            Some("user") => self.acknowledged(event),
            Some("tool_progress") => self.progressed(event),
            Some("rate_limit_event") => {
                event.get("rate_limit_info").into_iter().for_each(plan::heard);
                Ok(())
            }
            Some("result") => {
                self.answer = Some(result(event)?);
                Ok(())
            }
            other => Err(unknown(&[other.unwrap_or_default()])),
        }
    }

    fn system(&mut self, event: &Object) -> Result<(), Wrong> {
        match text(event, "subtype") {
            Some("init") => self.started(event),
            Some(other) if !EXTRAS.iter().any(|extra| other.contains(extra)) => Ok(()),
            other => Err(unknown(&["system", other.unwrap_or_default()])),
        }
    }

    fn started(&mut self, event: &Object) -> Result<(), Wrong> {
        if self.session.is_some() {
            return Err(UNREADABLE);
        }
        if let Some(open) = opened(event, &self.version, &self.tools) {
            let why = format!("started with more than WordPerch allows: {open}");
            return Err((Problem::NotAllowed, why.into()));
        }
        let session = text(event, "session_id").filter(|id| !id.trim().is_empty());
        self.session = Some(session.ok_or(UNREADABLE)?.to_owned());
        let wanted = self.model.as_deref().unwrap_or_default();
        let wanted = wanted.split('[').next().unwrap_or_default();
        let answering = text(event, "model").filter(|id| id.starts_with("claude-") && id.contains(wanted));
        self.answering = Some(answering.ok_or(MODEL)?.to_owned());
        Ok(())
    }

    fn assistant(&mut self, message: &Object, replies: &mut Replies) -> Result<(), Wrong> {
        let model = text(message, "model");
        if model != self.answering.as_deref() {
            return Err(MODEL);
        }
        for part in parts(message)? {
            match text(part, "type") {
                Some("text" | "redacted_thinking") => {}
                Some("thinking") => self.thought(part, replies),
                Some("tool_use") => self.called(part, replies)?,
                other => return Err(unknown(&["assistant", other.unwrap_or_default()])),
            }
        }
        Ok(())
    }

    fn streamed(&mut self, line: &Object, replies: &mut Replies) {
        self.streams = true;
        let Some(event) = line.get("event").and_then(Value::as_object) else {
            return;
        };
        let delta = event.get("delta").and_then(Value::as_object);
        let thought = delta.filter(|delta| text(delta, "type") == Some("thinking_delta"));
        match text(event, "type") {
            Some("content_block_delta") => {
                let words = thought.and_then(|delta| text(delta, "thinking")).unwrap_or_default();
                if !words.is_empty() {
                    self.thinking = true;
                    replies.reasoning(words, false);
                }
            }
            Some("content_block_stop") if std::mem::take(&mut self.thinking) => replies.reasoning("", true),
            _ => {}
        }
    }

    fn thought(&self, part: &Object, replies: &mut Replies) {
        let words = text(part, "thinking").unwrap_or_default();
        if !self.streams && !words.trim().is_empty() {
            replies.reasoning(words, true);
        }
    }

    fn called(&mut self, part: &Object, replies: &mut Replies) -> Result<(), Wrong> {
        let name = text(part, "name").unwrap_or_default();
        if name != TOOL {
            replies.used_tool(wordperchs(&self.tools, name).ok_or(FOREIGN)?);
        }
        self.calls.push(text(part, "id").ok_or(UNREADABLE)?.to_owned());
        Ok(())
    }

    fn knows(&self, call: Option<&str>) -> bool {
        call.is_some_and(|id| self.calls.iter().any(|known| known == id))
    }

    fn progressed(&self, event: &Object) -> Result<(), Wrong> {
        if inside_another(event) || !self.knows(text(event, "tool_use_id")) {
            return Err(unknown(&["tool_progress"]));
        }
        Ok(())
    }

    fn acknowledged(&self, event: &Object) -> Result<(), Wrong> {
        let message = message(event)?;
        let parts = parts(message)?;
        let result =
            |part: &&Object| text(part, "type") == Some("tool_result") && self.knows(text(part, "tool_use_id"));
        let own_note = event.get("isSynthetic") == Some(&Value::Bool(true)) && text(message, "role") == Some("user");
        let note = |part: &&Object| own_note && text(part, "type") == Some("text");
        let known = !parts.is_empty() && (parts.iter().all(result) || parts.iter().all(note));
        if known && !inside_another(event) {
            return Ok(());
        }
        let strange = parts.iter().find(|part| !result(part)).or_else(|| parts.first());
        let kind = strange.and_then(|part| text(part, "type")).unwrap_or_default();
        Err(unknown(&["user", kind]))
    }
}

fn inside_another(event: &Object) -> bool {
    event.get("parent_tool_use_id").is_some_and(|parent| !parent.is_null())
}

fn refusal(event: &Object) -> Wrong {
    match text(event, "error") {
        None | Some("authentication_failed" | "oauth_org_not_allowed") => SIGNED_OUT,
        Some("account_on_hold" | "verification_required" | "billing_error") => ACCOUNT,
        Some("rate_limit") => LIMIT,
        Some("overloaded" | "server_error") => BUSY,
        Some(_) => REFUSED,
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
        return Err(DENIED);
    }
    let output = event.get("structured_output").filter(|output| output.is_object());
    output.map(Value::to_string).ok_or(UNREADABLE)
}

fn wordperchs<'a>(tools: &'a Tools, name: &str) -> Option<&'a str> {
    name.starts_with("mcp__").then(|| tools.known(name))?
}

fn connected(init: &Object, server: &str) -> bool {
    let servers = init.get("mcp_servers").and_then(Value::as_array);
    let Some([only]) = servers.map(Vec::as_slice) else {
        return false;
    };
    let is = |name: &str, wanted: &str| only.get(name).and_then(Value::as_str) == Some(wanted);
    is("name", server) && is("status", "connected")
}

fn opened(init: &Object, version: &str, wordperch: &Tools) -> Option<&'static str> {
    let is = |name: &str, wanted: &str| text(init, name) == Some(wanted);
    let ours = |tool: &Value| {
        let name = tool.as_str().unwrap_or_default();
        name == TOOL || wordperchs(wordperch, name).is_some()
    };
    let only_answers = init
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|tools| tools.iter().any(|tool| tool == TOOL) && tools.iter().all(ours));
    let built_in = |plugin: &Value| plugin.get("path").and_then(Value::as_str) == Some("builtin");
    let plugins = init.get("plugins").is_none_or(|plugins| {
        let plugins = plugins.as_array();
        plugins.is_some_and(|plugins| plugins.iter().all(built_in))
    });
    let directories = init.get("additional_directories").is_none_or(Value::is_null);
    let checks = [
        ("claude_code_version", is("claude_code_version", version)),
        ("tools", only_answers),
        ("mcp_servers", connected(init, &wordperch.server)),
        ("slash_commands", empty(init, "slash_commands")),
        ("skills", empty(init, "skills")),
        ("apiKeySource", is("apiKeySource", "none")),
        ("permissionMode", is("permissionMode", "dontAsk")),
        ("cwd", is("cwd", WORK)),
        (
            "additional_directories",
            directories || empty(init, "additional_directories"),
        ),
        ("plugins", plugins),
    ];
    checks.into_iter().find(|(_, closed)| !closed).map(|(name, _)| name)
}

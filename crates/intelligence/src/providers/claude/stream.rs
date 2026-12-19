use std::sync::LazyLock;

use base64::Engine as _;
use serde_json::{Map, Value};
use wordperch_core::utf16;

use super::{ClaudeFailure, ClaudeModel, ClaudeProblem};
use crate::providers::codex::{Answer, passage_answer};
use crate::providers::pattern::Pattern;

fn pattern(text: &str) -> Pattern {
    Pattern::new(text)
}

static SHA256: LazyLock<Pattern> = LazyLock::new(|| pattern("^[0-9a-f]{64}$"));
static SCOPE: LazyLock<Pattern> = LazyLock::new(|| pattern("^[a-z:_.-]{1,64}$"));
static ESCAPES: LazyLock<Pattern> = LazyLock::new(|| pattern("\u{1b}\\[[0-9;?]*[A-Za-z]|\u{1b}\\][^\u{07}]*\u{07}"));
static ADDRESSES: LazyLock<Pattern> = LazyLock::new(|| pattern("https?://[^ \t\n\u{0B}\u{0C}\r]+"));
static TOKENS: LazyLock<Pattern> = LazyLock::new(|| pattern("[A-Za-z0-9_\\-.~#+/=%]{16,}"));

pub const CREDENTIALS_LIMIT: usize = 64 << 10;

fn text<'a>(json: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    json.get(name).and_then(Value::as_str)
}

fn fail(problem: ClaudeProblem) -> ClaudeFailure {
    ClaudeFailure::new(problem)
}

pub fn account(reply: &str) -> Option<super::ClaudeAccount> {
    let Ok(Value::Object(status)) = serde_json::from_str::<Value>(reply) else {
        return None;
    };
    let logged_in = status.get("loggedIn").and_then(Value::as_bool) == Some(true);
    let method = status.get("authMethod").and_then(primitive);
    let provider = status.get("apiProvider").and_then(primitive);
    Some(if !logged_in {
        super::ClaudeAccount::SignedOut
    } else if method.as_deref() == Some("claude.ai") && provider.as_deref() == Some("firstParty") {
        super::ClaudeAccount::Plan
    } else {
        super::ClaudeAccount::Other
    })
}

fn primitive(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

pub fn answer(
    stream: &str,
    passage: &str,
    version: &str,
    model: ClaudeModel,
    working_directory: &str,
) -> Result<Answer, ClaudeFailure> {
    let mut state = Events::default();
    for line in utf16::lines(stream).into_iter().filter(|l| !utf16::is_blank(l)) {
        if state.answer.is_some() {
            return Err(fail(ClaudeProblem::Response));
        }
        let Ok(Value::Object(event)) = serde_json::from_str::<Value>(line) else {
            return Err(fail(ClaudeProblem::Response));
        };
        state.event(&event, passage, version, model, working_directory)?;
    }
    state.answer.ok_or_else(|| fail(ClaudeProblem::Response))
}

#[derive(Default)]
struct Events {
    initialized: bool,
    session: Option<String>,
    actual: Option<String>,
    answer: Option<Answer>,
    structured: Vec<String>,
}

impl Events {
    fn event(
        &mut self,
        event: &Map<String, Value>,
        passage: &str,
        version: &str,
        model: ClaudeModel,
        working_directory: &str,
    ) -> Result<(), ClaudeFailure> {
        let kind = text(event, "type");
        if kind != Some("system") {
            if !self.initialized {
                return Err(fail(ClaudeProblem::Isolation));
            }
            if text(event, "session_id") != self.session.as_deref() {
                return Err(fail(ClaudeProblem::Response));
            }
        }
        match kind {
            Some("system") => self.system(event, version, model, working_directory),
            Some("assistant") => self.assistant(event),
            Some("user") => self.user(event),
            Some("rate_limit_event") => Ok(()),
            Some("result") => {
                self.answer = Some(result(event, passage)?);
                Ok(())
            }
            _ => Err(fail(ClaudeProblem::Isolation)),
        }
    }

    fn system(
        &mut self,
        event: &Map<String, Value>,
        version: &str,
        model: ClaudeModel,
        working_directory: &str,
    ) -> Result<(), ClaudeFailure> {
        match text(event, "subtype") {
            Some("init") => {
                if self.initialized {
                    return Err(fail(ClaudeProblem::Response));
                }
                isolated(event, version, working_directory)?;
                let session = text(event, "session_id").filter(|s| !utf16::is_blank(s));
                self.session = Some(session.ok_or_else(|| fail(ClaudeProblem::Response))?.to_owned());
                let actual = text(event, "model");
                if !actual.is_some_and(|a| a.starts_with("claude-") && a.contains(model.family())) {
                    return Err(fail(ClaudeProblem::Model));
                }
                self.actual = actual.map(str::to_owned);
                self.initialized = true;
                Ok(())
            }
            Some(subtype)
                if !["hook", "tool", "plugin", "mcp", "file", "permission"]
                    .iter()
                    .any(|w| subtype.contains(w)) =>
            {
                Ok(())
            }
            _ => Err(fail(ClaudeProblem::Isolation)),
        }
    }

    fn assistant(&mut self, event: &Map<String, Value>) -> Result<(), ClaudeFailure> {
        let message = event
            .get("message")
            .and_then(Value::as_object)
            .ok_or_else(|| fail(ClaudeProblem::Response))?;
        if text(message, "model") == Some("<synthetic>") {
            return Err(fail(ClaudeProblem::SignedOut));
        }
        if text(message, "model") != self.actual.as_deref() {
            return Err(fail(ClaudeProblem::Model));
        }
        for part in parts(message)? {
            match text(part, "type") {
                Some("text" | "thinking" | "redacted_thinking") => {}
                Some("tool_use") => self.tool_use(part)?,
                _ => return Err(fail(ClaudeProblem::Isolation)),
            }
        }
        Ok(())
    }

    fn tool_use(&mut self, part: &Map<String, Value>) -> Result<(), ClaudeFailure> {
        if text(part, "name") != Some("StructuredOutput") {
            return Err(fail(ClaudeProblem::Isolation));
        }
        let id = text(part, "id").ok_or_else(|| fail(ClaudeProblem::Response))?;
        self.structured.push(id.to_owned());
        Ok(())
    }

    fn user(&self, event: &Map<String, Value>) -> Result<(), ClaudeFailure> {
        let message = event
            .get("message")
            .and_then(Value::as_object)
            .ok_or_else(|| fail(ClaudeProblem::Response))?;
        let parts = parts(message)?;
        let acknowledged = |part: &Map<String, Value>| {
            text(part, "type") == Some("tool_result")
                && text(part, "tool_use_id").is_some_and(|id| self.structured.iter().any(|s| s == id))
        };
        if parts.is_empty() || !parts.iter().all(|p| acknowledged(p)) {
            return Err(fail(ClaudeProblem::Isolation));
        }
        Ok(())
    }
}

fn parts(message: &Map<String, Value>) -> Result<Vec<&Map<String, Value>>, ClaudeFailure> {
    match message.get("content") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) => list
            .iter()
            .map(|p| p.as_object().ok_or_else(|| fail(ClaudeProblem::Response)))
            .collect(),
        Some(_) => Err(fail(ClaudeProblem::Response)),
    }
}

fn result(event: &Map<String, Value>, passage: &str) -> Result<Answer, ClaudeFailure> {
    if text(event, "subtype") != Some("success") || event.get("is_error").and_then(Value::as_bool) != Some(false) {
        return Err(fail(ClaudeProblem::Response));
    }
    if event
        .get("permission_denials")
        .and_then(Value::as_array)
        .is_some_and(|d| !d.is_empty())
    {
        return Err(fail(ClaudeProblem::Isolation));
    }
    let Some(Value::Object(output)) = event.get("structured_output") else {
        return Err(fail(ClaudeProblem::Evidence));
    };
    let printed = Value::Object(output.clone()).to_string();
    passage_answer(&printed, passage).ok_or_else(|| fail(ClaudeProblem::Evidence))
}

fn isolated(init: &Map<String, Value>, version: &str, working_directory: &str) -> Result<(), ClaudeFailure> {
    let list = |name: &str| -> Result<Vec<String>, ClaudeFailure> {
        init.get(name)
            .and_then(Value::as_array)
            .ok_or_else(|| fail(ClaudeProblem::Isolation))?
            .iter()
            .map(|v| primitive(v).ok_or_else(|| fail(ClaudeProblem::Isolation)))
            .collect()
    };
    let empty_array = |name: &str| init.get(name).and_then(Value::as_array).is_some_and(Vec::is_empty);
    let plugins = match init.get("plugins") {
        None => true,
        Some(Value::Array(list)) => list
            .iter()
            .all(|p| p.as_object().and_then(|p| text(p, "path")) == Some("builtin")),
        Some(_) => return Err(fail(ClaudeProblem::Isolation)),
    };
    let ok = text(init, "claude_code_version") == Some(version)
        && list("tools")? == ["StructuredOutput"]
        && list("slash_commands")?.is_empty()
        && list("skills")?.is_empty()
        && empty_array("mcp_servers")
        && text(init, "apiKeySource") == Some("none")
        && text(init, "permissionMode") == Some("dontAsk")
        && text(init, "cwd") == Some(working_directory)
        && (matches!(init.get("additional_directories"), None | Some(Value::Null))
            || empty_array("additional_directories"))
        && plugins;
    if ok {
        Ok(())
    } else {
        Err(fail(ClaudeProblem::Isolation))
    }
}

pub fn valid_code(code: &str) -> bool {
    (8..=2048).contains(&utf16::utf16_len(code)) && code.chars().all(|c| ('\u{21}'..='\u{7e}').contains(&c))
}

pub fn clean_code(pasted: &str) -> String {
    utf16::trim(&pasted.replace("\u{1b}[200~", "").replace("\u{1b}[201~", "")).to_owned()
}

pub fn describe_code(code: &str) -> String {
    let mut parts = vec![format!("{} characters", utf16::utf16_len(code))];
    if code.chars().any(utf16::is_iso_control) {
        parts.push("control characters, perhaps from Ctrl+V in a terminal".to_owned());
    }
    if code
        .chars()
        .any(|c| utf16::is_whitespace(c) && !utf16::is_iso_control(c))
    {
        parts.push("spaces".to_owned());
    }
    if code.chars().any(|c| c > '\u{7e}') {
        parts.push("non-ASCII characters".to_owned());
    }
    parts.join(", ")
}

pub fn valid_authorize_url(text: &str) -> bool {
    let Some(query) = text.strip_prefix("https://claude.ai/oauth/authorize?") else {
        return false;
    };
    utf16::utf16_len(text) <= 4096
        && !query.is_empty()
        && !text
            .chars()
            .any(|c| utf16::is_whitespace(c) || utf16::is_iso_control(c))
        && uri_query(query)
}

fn uri_query(query: &str) -> bool {
    let bytes: Vec<char> = query.chars().collect();
    let mut i = 0;
    while let Some(&c) = bytes.get(i) {
        if c == '%' {
            let hex = |at: usize| bytes.get(at).is_some_and(char::is_ascii_hexdigit);
            if !(hex(i + 1) && hex(i + 2)) {
                return false;
            }
            i += 3;
            continue;
        }
        let allowed = c.is_ascii_alphanumeric() || "-_.!~*'();/?:@&=+$,[]".contains(c) || !c.is_ascii();
        if !allowed {
            return false;
        }
        i += 1;
    }
    true
}

pub fn redact(raw: &str) -> String {
    let line = ESCAPES.replace_all(raw, "");
    let line = ADDRESSES.replace_all(&line, "…");
    let line = TOKENS.replace_all(&line, "…");
    let kept: String = line.chars().filter(|c| !utf16::is_iso_control(*c)).collect();
    utf16::take(utf16::trim(&kept), 240).into_owned()
}

#[derive(Clone, PartialEq, Eq)]
pub struct CredentialsReport {
    pub from: String,
    pub(crate) credentials: zeroize::Zeroizing<String>,
    pub account: String,
    pub copy_account: String,
}

impl std::fmt::Debug for CredentialsReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CredentialsReport(redacted)")
    }
}

impl CredentialsReport {
    pub fn parse(encoded: &str) -> Option<Self> {
        let engine = base64::engine::GeneralPurpose::new(
            &base64::alphabet::STANDARD,
            base64::engine::GeneralPurposeConfig::new()
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
        );
        let bytes = zeroize::Zeroizing::new(engine.decode(encoded.as_bytes()).ok()?);
        let Ok(Value::Object(json)) = serde_json::from_slice::<Value>(&bytes) else {
            return None;
        };
        let field = |key: &str| -> Option<String> {
            match json.get(key) {
                None | Some(Value::Null) => Some(String::new()),
                Some(value) => primitive(value),
            }
        };
        Some(Self {
            from: field("from")?,
            credentials: zeroize::Zeroizing::new(field("credentials")?),
            account: field("account")?,
            copy_account: field("copyAccount")?,
        })
    }

    pub fn problem(&self) -> Option<&'static str> {
        if !SHA256.is_match(&self.from) {
            Some("The run started without a sign-in")
        } else if self.account.is_empty() || self.account != self.copy_account {
            Some("The refreshed sign-in belongs to another account")
        } else if !expected(&self.credentials) {
            Some("The refreshed sign-in is not in the expected shape")
        } else {
            None
        }
    }
}

pub fn expected(text: &str) -> bool {
    if utf16::utf16_len(text) > CREDENTIALS_LIMIT {
        return false;
    }
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    if root.len() != 1 {
        return false;
    }
    let Some(Value::Object(oauth)) = root.get("claudeAiOauth") else {
        return false;
    };
    if !["accessToken", "refreshToken", "expiresAt"]
        .iter()
        .all(|k| oauth.contains_key(*k))
    {
        return false;
    }
    oauth.iter().all(|(key, value)| match (key.as_str(), value) {
        ("accessToken" | "refreshToken", Value::String(s)) => {
            (1..=8192).contains(&utf16::utf16_len(s)) && !s.chars().any(utf16::is_iso_control)
        }
        ("expiresAt", Value::Number(_)) | ("subscriptionType" | "rateLimitTier", Value::Null) => true,
        ("scopes", Value::Array(list)) => {
            list.len() <= 32 && list.iter().all(|s| s.as_str().is_some_and(|s| SCOPE.is_match(s)))
        }
        ("subscriptionType" | "rateLimitTier", Value::String(s)) => utf16::utf16_len(s) <= 64,
        _ => false,
    })
}

use std::sync::LazyLock;

use base64::Engine as _;
use serde_json::Value;
use wordperch_core::utf16;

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

fn primitive(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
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

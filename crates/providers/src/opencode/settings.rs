use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use wordperch_providers_api::turns::SERVER;

use super::relay;

pub const CONFIG_PROVIDER: &str = "wordperch";
pub const PLACEHOLDER: &str = "wordperch-relay-adds-the-key";
const PACKAGE: &str = "@opencode/ai/providers/openrouter";
const HIDDEN_AGENTS: [&str; 6] = ["title", "summary", "compaction", "explore", "general", "plan"];
const DENIED: [&str; 7] = [
    "skill.use",
    "plugin.use",
    "websearch.use",
    "integration.connect",
    "integration.use",
    "experimental.permission.save",
    "experimental.server.pair",
];

const DENIED_TOOLS: [&str; 17] = [
    "shell",
    "bash",
    "task",
    "subagent",
    "edit",
    "write",
    "apply_patch",
    "patch",
    "multiedit",
    "webfetch",
    "websearch",
    "codesearch",
    "skill",
    "lsp",
    "todowrite",
    "todoread",
    "read",
];

fn policies() -> Vec<Value> {
    let rule =
        |action: &str, resource: &str, effect: &str| json!({"action": action, "resource": resource, "effect": effect});
    let mut rules: Vec<Value> = DENIED.iter().map(|action| rule(action, "*", "deny")).collect();
    rules.push(rule("integration.use", CONFIG_PROVIDER, "allow"));
    rules.push(rule("mcp.use", "*", "deny"));
    rules.push(rule("mcp.use", SERVER, "allow"));
    rules.extend(
        DENIED_TOOLS
            .iter()
            .map(|tool| rule("tool.use", &format!("{tool}*"), "deny")),
    );
    rules
}

fn model_shaped(model: &str) -> bool {
    let Some((vendor, rest)) = model.split_once('/') else {
        return false;
    };
    let (name, variant) = rest.split_once(':').map_or((rest, None), |(n, v)| (n, Some(v)));
    let part = |p: &str| {
        p.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
            && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    };
    part(vendor)
        && part(name)
        && variant.is_none_or(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

fn relay_shaped(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let Some(address) = rest.strip_suffix(&format!(":{}/api/v1", relay::PORT)) else {
        return false;
    };
    ipv4(address)
}

pub(super) fn ipv4(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

pub fn session_model(model: &str) -> String {
    format!("{CONFIG_PROVIDER}/{model}")
}

pub fn config(model: &str, relay: &str) -> Result<Value, &'static str> {
    if !model_shaped(model) {
        return Err("model");
    }
    if !relay_shaped(relay) {
        return Err("the relay is reached only at its internal address");
    }
    let agents: Map<String, Value> = HIDDEN_AGENTS
        .iter()
        .map(|a| ((*a).to_owned(), json!({"disabled": true})))
        .collect();
    Ok(json!({
        "model": session_model(model),
        "permissions": [
            {"action": "*", "resource": "*", "effect": "deny"},
            {"action": format!("{SERVER}_*"), "resource": "*", "effect": "allow"},
        ],
        "providers": {CONFIG_PROVIDER: {
            "name": "WordPerch",
            "package": PACKAGE,
            "settings": {"apiKey": PLACEHOLDER, "baseURL": relay},
            "models": {model: {"name": model}},
        }},
        "enabled_providers": [CONFIG_PROVIDER],
        "update": "disable",
        "share": "disabled",
        "formatter": false,
        "snapshots": false,
        "plugins": [],
        "instructions": [],
        "agents": agents,
        "policies": policies(),
    }))
}

pub fn environment(model: &str, relay: &str) -> Result<BTreeMap<String, String>, &'static str> {
    let config = config(model, relay)?.to_string();
    let pairs = [
        ("HOME", "/tmp"),
        ("XDG_CONFIG_HOME", "/tmp/.config"),
        ("XDG_DATA_HOME", "/tmp/.local/share"),
        ("XDG_STATE_HOME", "/tmp/.local/state"),
        ("XDG_CACHE_HOME", "/tmp/.cache"),
        ("TMPDIR", "/tmp"),
        ("PATH", "/opt/opencode"),
        ("LD_LIBRARY_PATH", "/lib"),
        ("LANG", "C.UTF-8"),
        ("SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt"),
        ("OPENCODE_DISABLE_PROJECT_CONFIG", "1"),
        ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
        ("OPENCODE_DISABLE_CLAUDE_CODE", "1"),
        ("OPENCODE_DISABLE_CLAUDE_CODE_SKILLS", "1"),
        ("OPENCODE_DISABLE_CLAUDE_CODE_PROMPT", "1"),
        ("OPENCODE_DISABLE_FILEWATCHER", "1"),
        ("OPENCODE_DISABLE_MODELS_FETCH", "1"),
        ("DO_NOT_TRACK", "1"),
    ];
    let mut out: BTreeMap<String, String> = pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    out.insert("OPENCODE_CONFIG_CONTENT".into(), config);
    Ok(out)
}

use super::{ClaudeProvider, CodexProvider, Entry, RouterRoute, Wiring, claude_entry, codex_entry, readers_open_code};

pub(super) struct Listed {
    pub(super) entries: Vec<Entry>,
    pub(super) claude: Option<ClaudeProvider>,
    pub(super) codex: Option<CodexProvider>,
    pub(super) open_router: Option<String>,
}

const ONCE_CONNECTED: [&str; 2] = ["claude", "codex"];

pub(super) fn environment(env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Listed {
    let mut listed = named(env);
    if wiring.hosting.harnesses.connected().is_some() {
        for id in ONCE_CONNECTED {
            if !listed.iter().any(|known| known == id) {
                listed.push(id.to_owned());
            }
        }
    }
    offered(&listed, env, wiring)
}

fn named(env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let named: Vec<String> = env("WORDPERCH_AI_PROVIDERS")
        .unwrap_or_default()
        .split(',')
        .map(|n| wordperch_core::utf16::trim(n).to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    let mut listed: Vec<String> = Vec::new();
    for name in &named {
        if listed.contains(name) {
            off(
                "WORDPERCH_AI_PROVIDERS",
                "WORDPERCH_AI_PROVIDERS lists a provider twice.",
            );
        } else {
            listed.push(name.clone());
        }
    }
    listed
}

fn offered(listed: &[String], env: &dyn Fn(&str) -> Option<String>, wiring: &Wiring) -> Listed {
    let mut entries = Vec::new();
    let mut voice = None;
    let mut claude = None;
    let mut open_router = None;
    for id in listed {
        match id.as_str() {
            "openrouter" => match RouterRoute::from_env(env) {
                Ok(route) => {
                    entries.push(readers_open_code(wiring, Some(&route)));
                    open_router = Some(route.model);
                }
                Err(reason) => off(id, &reason),
            },
            "claude" => {
                let (entry, provider) = claude_entry(wiring);
                entries.push(entry);
                claude = Some(provider);
            }
            "codex" => {
                let (entry, provider) = codex_entry(wiring);
                entries.push(entry);
                voice = Some(provider);
            }
            "openai" => off(
                id,
                &format!("WORDPERCH_AI_PROVIDERS can't include openai yet. {OPENAI_WAITING}"),
            ),
            other => off(other, &format!("WORDPERCH_AI_PROVIDERS: unknown provider {other}.")),
        }
    }
    Listed {
        entries,
        claude,
        codex: voice,
        open_router,
    }
}

pub const OPENAI_WAITING: &str = "OpenAI API keys run only once their route qualifies (#170).";

fn off(provider: &str, reason: &str) {
    tracing::warn!(provider, reason, "AI stays off for this provider");
}

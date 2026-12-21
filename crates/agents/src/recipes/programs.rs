use super::{LaunchMode, SignInMethod};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Program {
    pub id: &'static str,
    pub provider: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub vendor: &'static str,
    pub terms: &'static str,
    pub sources: &'static [&'static str],
    pub domains: &'static [&'static str],
    pub tools: &'static [&'static str],
    pub launch: LaunchMode,
    pub sign_in: SignInMethod,
    pub memory_mib: i64,
    pub processes: i64,
    pub needs_libraries: bool,
}

pub const LIBRARY_SOURCES: &[&str] = &["https://snapshot.debian.org/archive/debian/"];

pub const PROGRAMS: [Program; 3] = [
    Program {
        id: "claude",
        provider: "claude",
        label: "Claude",
        name: "Claude",
        vendor: "Anthropic",
        terms: "https://code.claude.com/docs/en/legal-and-compliance",
        sources: &["https://downloads.claude.ai/claude-code-releases/"],
        domains: &["anthropic.com", "claude.ai", "claude.com"],
        tools: &[],
        launch: LaunchMode::StreamJson,
        sign_in: SignInMethod::PasteCode,
        memory_mib: 2048,
        processes: 256,
        needs_libraries: true,
    },
    Program {
        id: "codex",
        provider: "codex",
        label: "ChatGPT plan with Codex",
        name: "Codex",
        vendor: "OpenAI",
        terms: "https://openai.com/policies/terms-of-use/",
        sources: &["https://github.com/openai/codex/releases/download/"],
        domains: &["openai.com", "chatgpt.com"],
        tools: &[],
        launch: LaunchMode::StreamJson,
        sign_in: SignInMethod::DeviceCode,
        memory_mib: 1024,
        processes: 256,
        needs_libraries: false,
    },
    Program {
        id: "opencode",
        provider: "openrouter",
        label: "OpenRouter",
        name: "OpenCode",
        vendor: "OpenCode",
        terms: "https://github.com/anomalyco/opencode/blob/dev/LICENSE",
        sources: &["https://github.com/anomalyco/opencode/releases/download/"],
        domains: &["openrouter.ai"],
        tools: &[],
        launch: LaunchMode::Acp,
        sign_in: SignInMethod::PasteCode,
        memory_mib: 1024,
        processes: 256,
        needs_libraries: true,
    },
];

pub fn program(id: &str) -> Option<&'static Program> {
    PROGRAMS.iter().find(|p| p.id == id)
}

pub fn provider_of(program_id: &str) -> &str {
    program(program_id).map_or(program_id, |p| p.provider)
}

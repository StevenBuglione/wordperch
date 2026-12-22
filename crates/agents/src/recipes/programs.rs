use std::borrow::Cow;

use super::{LaunchMode, SignInMethod};

pub type Text = Cow<'static, str>;
pub type Texts = Cow<'static, [Text]>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub id: Text,
    pub provider: Text,
    pub label: Text,
    pub name: Text,
    pub vendor: Text,
    pub terms: Text,
    pub sources: Texts,
    pub domains: Texts,
    pub launch: LaunchMode,
    pub sign_in: SignInMethod,
    pub memory_mib: i64,
    pub processes: i64,
    pub needs_libraries: bool,
    pub companions: Texts,
}

pub const LIBRARY_SOURCE: Text = Cow::Borrowed("https://snapshot.debian.org/archive/debian/");

pub static PROGRAMS: [Program; 3] = [
    Program {
        id: Cow::Borrowed("claude"),
        provider: Cow::Borrowed("claude"),
        label: Cow::Borrowed("Claude"),
        name: Cow::Borrowed("Claude"),
        vendor: Cow::Borrowed("Anthropic"),
        terms: Cow::Borrowed("https://code.claude.com/docs/en/legal-and-compliance"),
        sources: Cow::Borrowed(&[Cow::Borrowed("https://downloads.claude.ai/claude-code-releases/")]),
        domains: Cow::Borrowed(&[
            Cow::Borrowed("anthropic.com"),
            Cow::Borrowed("claude.ai"),
            Cow::Borrowed("claude.com"),
        ]),
        launch: LaunchMode::StreamJson,
        sign_in: SignInMethod::PasteCode,
        memory_mib: 2048,
        processes: 256,
        needs_libraries: true,
        companions: Cow::Borrowed(&[]),
    },
    Program {
        id: Cow::Borrowed("codex"),
        provider: Cow::Borrowed("codex"),
        label: Cow::Borrowed("ChatGPT plan with Codex"),
        name: Cow::Borrowed("Codex"),
        vendor: Cow::Borrowed("OpenAI"),
        terms: Cow::Borrowed("https://openai.com/policies/terms-of-use/"),
        sources: Cow::Borrowed(&[Cow::Borrowed("https://github.com/openai/codex/releases/download/")]),
        domains: Cow::Borrowed(&[Cow::Borrowed("openai.com"), Cow::Borrowed("chatgpt.com")]),
        launch: LaunchMode::StreamJson,
        sign_in: SignInMethod::DeviceCode,
        memory_mib: 1024,
        processes: 256,
        needs_libraries: false,
        companions: Cow::Borrowed(&[Cow::Borrowed("codex-code-mode-host")]),
    },
    Program {
        id: Cow::Borrowed("opencode"),
        provider: Cow::Borrowed("openrouter"),
        label: Cow::Borrowed("OpenRouter"),
        name: Cow::Borrowed("OpenCode"),
        vendor: Cow::Borrowed("OpenCode"),
        terms: Cow::Borrowed("https://github.com/anomalyco/opencode/blob/dev/LICENSE"),
        sources: Cow::Borrowed(&[Cow::Borrowed(
            "https://github.com/anomalyco/opencode/releases/download/",
        )]),
        domains: Cow::Borrowed(&[Cow::Borrowed("openrouter.ai")]),
        launch: LaunchMode::Acp,
        sign_in: SignInMethod::PasteCode,
        memory_mib: 1024,
        processes: 256,
        needs_libraries: true,
        companions: Cow::Borrowed(&[]),
    },
];

pub fn program(id: &str) -> Option<&'static Program> {
    PROGRAMS.iter().find(|p| p.id == id)
}

pub fn provider_of(program_id: &str) -> &str {
    program(program_id).map_or(program_id, |p| p.provider.as_ref())
}

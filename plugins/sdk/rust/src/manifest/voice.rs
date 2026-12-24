use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::protocol::Protocol;
use super::thinking::Thinking;

pub const ACTIONS: [&str; 9] = [
    "pause", "continue", "back", "forward", "chapter", "return", "bookmark", "note", "undo",
];
pub const MODEL_SETTING: &str = "model";
const MOST_VOICES: usize = 200;
const MOST_LANGUAGES: usize = 200;
const MOST_AGENTS: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceName {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl VoiceName {
    fn known(&self) -> bool {
        named(&self.id)
            && named(&self.name)
            && self.language.as_deref().is_none_or(|tag| word(tag, 35))
            && self.description.as_deref().is_none_or(named)
    }
}

pub(super) fn voices(at: &str, voices: &[VoiceName]) -> Option<String> {
    let ids: BTreeSet<&str> = voices.iter().map(|voice| voice.id.as_str()).collect();
    let fits = voices.len() <= MOST_VOICES && ids.len() == voices.len() && voices.iter().all(VoiceName::known);
    (!fits).then(|| {
        format!(
            "{at} may list {MOST_VOICES} voices, each with its own id, a name, and if known a language tag and a \
             description of 1 to 100 characters"
        )
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentName {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing a voice says it can do"
)]
pub struct VoiceSpec {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<AgentName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_query: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<VoiceName>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opens: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupts: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub functions: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<Thinking>,
    pub protocol: Protocol,
}

fn word(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn model(text: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    (1..=80).contains(&text.len()) && text.bytes().all(plain)
}

fn named(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= 100 && !text.chars().any(char::is_control)
}

impl VoiceSpec {
    pub fn asked(&self, model: Option<&str>) -> String {
        let model = model.map(str::trim).filter(|model| !model.is_empty());
        match (&self.model_query, model) {
            (Some(name), Some(model)) => format!("{}?{name}={}", self.path, escaped(model)),
            (Some(_) | None, _) => self.path.clone(),
        }
    }

    pub fn speaks(&self, language: &str) -> bool {
        let base = |tag: &str| tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
        self.languages.is_empty() || self.languages.iter().any(|known| base(known) == base(language))
    }

    fn offered(&self, out: &mut Vec<String>) {
        if self.provider.as_deref().is_some_and(|name| !named(name)) {
            out.push("voice.provider must be 1 to 100 characters, such as the company's name".into());
        }
        if self.agents.is_empty() {
            return;
        }
        if self.model_query.is_none() {
            out.push("voice.agents needs voice.modelQuery, which carries the chosen agent's id".into());
        }
        let known = |agent: &AgentName| model(&agent.id) && named(&agent.name);
        let ids: BTreeSet<&str> = self.agents.iter().map(|agent| agent.id.as_str()).collect();
        if self.agents.len() > MOST_AGENTS || ids.len() < self.agents.len() || !self.agents.iter().all(known) {
            out.push(format!(
                "voice.agents may name {MOST_AGENTS} agents, each with its own id and a name"
            ));
        }
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .protocol
            .problems()
            .iter()
            .map(|why| format!("voice.{why}"))
            .collect();
        if !matches!(self.protocol, Protocol::Lines { .. }) {
            out.push("voice.protocol must list the messages the agent sends".into());
        }
        if self.opens && !self.typed {
            out.push("voice.opens needs voice.typed: WordPerch asks for the opening with a typed line".into());
        }
        if self.model_query.as_deref().is_some_and(|name| !word(name, 40)) {
            out.push("voice.modelQuery must be a short name, such as model".into());
        }
        if self.languages.len() > MOST_LANGUAGES || self.languages.iter().any(|tag| !word(tag, 35)) {
            out.push("voice.languages must be language tags, such as en or pt-BR".into());
        }
        out.extend(voices("voice.voices", &self.voices));
        self.offered(&mut out);
        for unknown in self.actions.iter().filter(|action| !ACTIONS.contains(&action.as_str())) {
            out.push(format!(
                "voice.actions has an unknown action '{unknown}'; the actions are {}",
                ACTIONS.join(", ")
            ));
        }
        out
    }
}

fn escaped(text: &str) -> String {
    use std::fmt::Write as _;
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec() -> VoiceSpec {
        VoiceSpec {
            path: "v1/realtime".into(),
            provider: None,
            agents: Vec::new(),
            model_query: Some("model".into()),
            languages: vec!["en".into(), "pt-BR".into()],
            voices: Vec::new(),
            typed: true,
            opens: true,
            interrupts: true,
            functions: false,
            actions: vec!["bookmark".into()],
            thinking: None,
            protocol: Protocol::Lines {
                lines: vec![json!({"type": "ask", "text": "$text"})],
            },
        }
    }

    #[test]
    fn the_model_the_owner_enters_cannot_change_the_path() {
        assert_eq!(spec().asked(None), "v1/realtime");
        assert_eq!(spec().asked(Some(" ")), "v1/realtime");
        assert_eq!(
            spec().asked(Some("small/1&key=x#")),
            "v1/realtime?model=small%2F1%26key%3Dx%23"
        );
    }

    #[test]
    fn a_language_is_matched_without_its_region() {
        assert!(spec().speaks("en-GB") && spec().speaks("pt"));
        assert!(!spec().speaks("fr"));
        let any = VoiceSpec {
            languages: Vec::new(),
            ..spec()
        };
        assert!(any.speaks("fr"));
    }

    #[test]
    fn a_provider_offers_several_agents_through_the_model_query() {
        let agent = |id: &str| AgentName {
            id: id.into(),
            name: "Guide".into(),
        };
        let several = VoiceSpec {
            provider: Some("Harbor".into()),
            agents: vec![agent("guide-1.5"), agent("tutor")],
            ..spec()
        };
        assert_eq!(several.problems(), Vec::<String>::new());
        assert_eq!(several.asked(Some("guide-1.5")), "v1/realtime?model=guide-1.5");
        let wrong = VoiceSpec {
            provider: Some(" ".into()),
            agents: vec![agent("tutor"), agent("tutor")],
            model_query: None,
            ..spec()
        };
        assert_eq!(
            wrong.problems(),
            [
                "voice.provider must be 1 to 100 characters, such as the company's name",
                "voice.agents needs voice.modelQuery, which carries the chosen agent's id",
                "voice.agents may name 20 agents, each with its own id and a name",
            ]
        );
    }

    #[test]
    fn mistakes_in_a_voice_section_are_explained() {
        assert_eq!(spec().problems(), Vec::<String>::new());
        let wrong = VoiceSpec {
            typed: false,
            model_query: Some("a=b".into()),
            languages: vec!["en glish".into()],
            voices: vec![VoiceName {
                id: String::new(),
                name: "Alto".into(),
                language: None,
                description: None,
            }],
            actions: vec!["erase".into()],
            protocol: Protocol::Prompt,
            ..spec()
        };
        assert_eq!(
            wrong.problems(),
            [
                "voice.protocol must list the messages the agent sends",
                "voice.opens needs voice.typed: WordPerch asks for the opening with a typed line",
                "voice.modelQuery must be a short name, such as model",
                "voice.languages must be language tags, such as en or pt-BR",
                "voice.voices may list 200 voices, each with its own id, a name, and if known a language tag and a \
                 description of 1 to 100 characters",
                "voice.actions has an unknown action 'erase'; the actions are pause, continue, back, forward, chapter, return, bookmark, note, undo",
            ]
        );
    }
}

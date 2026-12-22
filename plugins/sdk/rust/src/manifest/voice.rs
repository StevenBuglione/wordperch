use serde::{Deserialize, Serialize};

use super::protocol::Protocol;

pub const ACTIONS: [&str; 1] = ["bookmark"];
pub const MODEL_SETTING: &str = "model";
const MOST_VOICES: usize = 200;
const MOST_LANGUAGES: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceName {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceSpec {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_query: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<VoiceName>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupts: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    pub protocol: Protocol,
}

fn word(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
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
        if self.model_query.as_deref().is_some_and(|name| !word(name, 40)) {
            out.push("voice.modelQuery must be a short name, such as model".into());
        }
        if self.languages.len() > MOST_LANGUAGES || self.languages.iter().any(|tag| !word(tag, 35)) {
            out.push("voice.languages must be language tags, such as en or pt-BR".into());
        }
        if self.voices.len() > MOST_VOICES || self.voices.iter().any(|voice| !named(&voice.id) || !named(&voice.name)) {
            out.push(format!(
                "voice.voices may name {MOST_VOICES} voices of 1 to 100 characters"
            ));
        }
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
            model_query: Some("model".into()),
            languages: vec!["en".into(), "pt-BR".into()],
            voices: Vec::new(),
            typed: true,
            interrupts: true,
            actions: vec!["bookmark".into()],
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
    fn mistakes_in_a_voice_section_are_explained() {
        assert_eq!(spec().problems(), Vec::<String>::new());
        let wrong = VoiceSpec {
            model_query: Some("a=b".into()),
            languages: vec!["en glish".into()],
            voices: vec![VoiceName {
                id: String::new(),
                name: "Alto".into(),
                language: None,
            }],
            actions: vec!["erase".into()],
            protocol: Protocol::Prompt,
            ..spec()
        };
        assert_eq!(
            wrong.problems(),
            [
                "voice.protocol must list the messages the agent sends",
                "voice.modelQuery must be a short name, such as model",
                "voice.languages must be language tags, such as en or pt-BR",
                "voice.voices may name 200 voices of 1 to 100 characters",
                "voice.actions has an unknown action 'erase'; the actions are bookmark",
            ]
        );
    }
}

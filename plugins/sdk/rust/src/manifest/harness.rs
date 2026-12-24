use serde::{Deserialize, Serialize};

use super::protocol::{ALLOWANCE, Protocol};
use super::supply::Supply;
use super::terminal::{OwnerOnly, Terminal};
use super::thinking::Thinking;
use super::voice::{VoiceName, voices};

const MODEL: &str = "$model";
const INSTRUCTIONS: &str = "$instructions";
const SCHEMA: &str = "$schema";
pub(super) const VOICE: &str = "$voice";
pub(super) const TOOLS_URL: &str = "$toolsUrl";
pub(super) const TOOLS_TOKEN: &str = "$toolsToken";
const MOST_ARGUMENTS: usize = 80;
const LONGEST_ARGUMENT: usize = 4096;
const RESULT_BYTES: std::ops::RangeInclusive<u32> = 4_096..=1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HarnessSpec {
    pub program: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<Launch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<Launch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<Launch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Launch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<VoiceName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<Terminal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_only: Option<OwnerOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_result_bytes: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opens: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<Supply>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub arguments: Vec<Argument>,
    pub protocol: Protocol,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<Thinking>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Always(String),
    WhenKnown(Vec<String>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Values<'a> {
    pub model: Option<&'a str>,
    pub instructions: Option<&'a str>,
    pub schema: Option<&'a str>,
    pub voice: Option<&'a str>,
    pub tools: Option<ToolServer<'a>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ToolServer<'a> {
    pub url: &'a str,
    pub token: &'a str,
}

impl std::fmt::Debug for ToolServer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ToolServer(redacted)")
    }
}

impl ToolServer<'_> {
    fn plain(&self) -> bool {
        let url = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'/' | b'-' | b'_');
        let token = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
        self.url.starts_with("http://")
            && self.url.bytes().all(url)
            && !self.token.is_empty()
            && self.token.bytes().all(token)
    }

    pub(super) fn place(&self, text: &str) -> Option<String> {
        self.plain()
            .then(|| text.replace(TOOLS_URL, self.url).replace(TOOLS_TOKEN, self.token))
    }
}

pub(super) fn names_tools(text: &str) -> bool {
    text.contains(TOOLS_URL) || text.contains(TOOLS_TOKEN)
}

fn named(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn model(id: &str) -> bool {
    (1..=100).contains(&id.len())
        && id.starts_with(|first: char| first.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'-'))
}

pub(super) fn speaker(id: &str) -> bool {
    model(id) && id.bytes().all(|b| !matches!(b, b':' | b'/'))
}

impl Values<'_> {
    fn fill(&self, argument: &str) -> Option<String> {
        match argument {
            MODEL => self.model.filter(|id| model(id)).map(str::to_owned),
            INSTRUCTIONS => self.instructions.map(str::to_owned),
            SCHEMA => self.schema.map(str::to_owned),
            spoken if spoken.contains(VOICE) => {
                let voice = self.voice.filter(|id| speaker(id))?;
                Some(spoken.replace(VOICE, voice))
            }
            tools if names_tools(tools) => self.tools?.place(tools),
            fixed => Some(fixed.to_owned()),
        }
    }
}

impl Launch {
    fn texts(&self) -> impl Iterator<Item = &String> {
        self.arguments.iter().flat_map(|argument| match argument {
            Argument::Always(text) => std::slice::from_ref(text),
            Argument::WhenKnown(group) => group.as_slice(),
        })
    }

    fn connects_tools(&self) -> bool {
        [TOOLS_URL, TOOLS_TOKEN]
            .iter()
            .all(|hole| self.texts().any(|text| text.contains(hole)) || self.protocol.mentions(hole))
    }

    pub fn arguments(&self, values: Values<'_>) -> Option<Vec<String>> {
        if values.model.is_some_and(|id| !model(id)) || values.voice.is_some_and(|id| !speaker(id)) {
            return None;
        }
        let mut out = Vec::new();
        for argument in &self.arguments {
            match argument {
                Argument::Always(text) => out.push(values.fill(text)?),
                Argument::WhenKnown(group) => {
                    let group: Option<Vec<String>> = group.iter().map(|text| values.fill(text)).collect();
                    out.extend(group.unwrap_or_default());
                }
            }
        }
        Some(out)
    }

    pub fn names_model(&self) -> bool {
        self.texts().any(|text| text == MODEL)
    }

    fn problems(&self, name: &str) -> Vec<String> {
        let protocol = self.protocol.problems();
        let mut out: Vec<String> = protocol.iter().map(|why| format!("harness.{name}.{why}")).collect();
        let texts: Vec<&String> = self.texts().collect();
        if texts.len() > MOST_ARGUMENTS
            || texts
                .iter()
                .any(|text| text.len() > LONGEST_ARGUMENT || text.contains('\0'))
        {
            out.push(format!(
                "harness.{name}.arguments may hold {MOST_ARGUMENTS} arguments of {LONGEST_ARGUMENT} bytes"
            ));
        }
        for wrong in texts {
            if wrong.starts_with('$')
                && ![MODEL, INSTRUCTIONS, SCHEMA, VOICE, TOOLS_URL, TOOLS_TOKEN].contains(&wrong.as_str())
            {
                out.push(format!(
                    "harness.{name}.arguments has an unknown placeholder '{wrong}'; use {MODEL}, {INSTRUCTIONS}, {SCHEMA}, {VOICE}, {TOOLS_URL} or {TOOLS_TOKEN}"
                ));
            }
        }
        out
    }
}

impl HarnessSpec {
    pub fn is_newer(&self) -> bool {
        self.models.is_some()
            || self.terminal.is_some()
            || self.owner_only.is_some()
            || self.supply.as_ref().is_some_and(Supply::is_newer)
    }

    pub fn places_voice(&self) -> bool {
        self.terminal.as_ref().is_some_and(Terminal::places_voice)
    }

    pub fn names_thinking(&self) -> bool {
        [&self.task, &self.conversation, &self.account, &self.models]
            .into_iter()
            .flatten()
            .any(|launch| launch.thinking.is_some())
    }

    pub fn allows_tools(&self) -> bool {
        [&self.task, &self.conversation, &self.account, &self.models]
            .into_iter()
            .flatten()
            .any(|launch| launch.protocol.mentions(ALLOWANCE))
    }

    pub fn listing(&self) -> Option<&Launch> {
        self.models.as_ref().or(self.account.as_ref())
    }

    fn speaks(&self, out: &mut Vec<String>) {
        out.extend(voices("harness.voices", &self.voices));
        if self.voices.iter().any(|voice| !speaker(&voice.id)) {
            out.push("harness.voices ids may use only letters, digits, '.', '_' and '-'".into());
        }
        let takes = |launch: &Launch| {
            launch.arguments.iter().any(|argument| match argument {
                Argument::Always(_) => false,
                Argument::WhenKnown(group) => group.iter().any(|text| text.contains(VOICE)),
            })
        };
        if !self.voices.is_empty() && !self.conversation.as_ref().is_some_and(takes) && !self.places_voice() {
            out.push(format!(
                "harness.voices needs {VOICE} in a list of its own in harness.conversation.arguments, or as a value in \
                 harness.terminal.files"
            ));
        }
    }

    fn talks_in_a_terminal(&self, out: &mut Vec<String>) {
        out.extend(self.owner_only.iter().flat_map(OwnerOnly::problems));
        if self.owner_only.is_some() && self.conversation.is_none() {
            out.push("harness.ownerOnly needs a harness.conversation".into());
        }
        let Some(terminal) = &self.terminal else { return };
        out.extend(terminal.problems());
        if self.conversation.is_none() || self.supply.is_none() {
            out.push("harness.terminal needs a harness.conversation and a harness.supply".into());
        }
        let question = self.supply.as_ref().is_some_and(|supply| supply.question.is_some());
        if terminal.asks() != question {
            out.push(
                "harness.supply.question and a page with a box in harness.terminal need each other: the reader answers in WordPerch, \
                 and WordPerch passes the answer on"
                    .into(),
            );
        }
        if self.owner_only.is_none() {
            out.push(
                "harness.terminal needs harness.ownerOnly: only the server's owner may use a program through its screen"
                    .into(),
            );
        }
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !named(&self.program) {
            out.push("harness.program must be a short lowercase name, such as opencode".into());
        }
        if self.task.is_none() && self.conversation.is_none() {
            out.push("harness needs a task or a conversation".into());
        }
        for (name, launch) in [
            ("task", &self.task),
            ("conversation", &self.conversation),
            ("account", &self.account),
            ("models", &self.models),
        ] {
            out.extend(launch.iter().flat_map(|launch| launch.problems(name)));
        }
        for (name, launch) in [("account", &self.account), ("models", &self.models)] {
            if launch.as_ref().is_some_and(|launch| launch.thinking.is_some()) {
                out.push(format!(
                    "harness.{name}.thinking means nothing; only harness.task and harness.conversation think"
                ));
            }
        }
        if self.task.as_ref().is_some_and(|task| !task.connects_tools()) {
            out.push(format!(
                "harness.task must connect the program to WordPerch's tools; put {TOOLS_URL} and {TOOLS_TOKEN} in its \
                 arguments or in a protocol.lines message"
            ));
        }
        if self.tool_result_bytes.is_some_and(|most| !RESULT_BYTES.contains(&most)) {
            out.push("harness.toolResultBytes must be from 4096 to 1000000".into());
        }
        if self.opens && (self.conversation.is_none() || self.terminal.is_some()) {
            out.push(
                "harness.opens needs a harness.conversation without a harness.terminal, which takes no typed line"
                    .into(),
            );
        }
        self.speaks(&mut out);
        self.talks_in_a_terminal(&mut out);
        if let Some(supply) = &self.supply {
            out.extend(supply.problems(self.account.is_some()));
            if self.task.is_none() {
                out.push("harness.supply needs a harness.task".into());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch() -> Launch {
        let group = |text: &str| Argument::WhenKnown(vec!["--model".into(), text.into()]);
        Launch {
            arguments: vec![
                Argument::Always("run".into()),
                group(MODEL),
                Argument::Always(INSTRUCTIONS.into()),
                Argument::WhenKnown(vec!["--tools".into(), "$toolsUrl".into(), "$toolsToken".into()]),
            ],
            protocol: Protocol::Prompt,
            thinking: None,
        }
    }

    #[test]
    fn a_command_line_is_filled_from_the_task() {
        let values = Values {
            instructions: Some("Be brief."),
            ..Values::default()
        };
        assert_eq!(launch().arguments(values), Some(vec!["run".into(), "Be brief.".into()]));
        let chosen = Values {
            model: Some("small-1"),
            ..values
        };
        assert_eq!(
            launch().arguments(chosen),
            Some(vec![
                "run".into(),
                "--model".into(),
                "small-1".into(),
                "Be brief.".into()
            ])
        );
        assert_eq!(launch().arguments(Values::default()), None);
    }

    #[test]
    fn a_model_name_can_never_be_an_option() {
        for bad in ["--yolo", "", "a b", "$HOME"] {
            let values = Values {
                model: Some(bad),
                instructions: Some("x"),
                ..Values::default()
            };
            assert_eq!(launch().arguments(values), None, "{bad}");
        }
    }

    #[test]
    fn the_picked_voice_reaches_the_command_line() {
        let voice = |id: &str| VoiceName {
            id: id.into(),
            name: "Calm".into(),
            language: None,
            description: Some("Steady and warm".into()),
        };
        let mut talk = launch();
        talk.arguments = vec![
            Argument::Always("talk".into()),
            Argument::WhenKnown(vec!["-c".into(), "voice=\"$voice\"".into()]),
        ];
        let filled = |id| {
            talk.arguments(Values {
                voice: id,
                ..Values::default()
            })
        };
        assert_eq!(filled(None), Some(vec!["talk".into()]));
        assert_eq!(
            filled(Some("calm")),
            Some(vec!["talk".into(), "-c".into(), "voice=\"calm\"".into()])
        );
        for bad in ["a\" b", "", "--yolo", "a/b"] {
            assert_eq!(filled(Some(bad)), None, "{bad}");
        }
        let mut spec = HarnessSpec {
            program: "assistant".into(),
            task: None,
            conversation: Some(talk.clone()),
            account: None,
            models: None,
            voices: vec![voice("calm"), voice("bright")],
            terminal: None,
            owner_only: None,
            tool_result_bytes: None,
            opens: false,
            supply: None,
        };
        assert_eq!(spec.problems(), Vec::<String>::new());
        spec.voices.push(voice("calm"));
        assert_eq!(spec.problems().len(), 1);
        spec.voices = vec![voice("a b")];
        assert_eq!(spec.problems().len(), 1);
        spec.voices = vec![voice("calm")];
        spec.conversation = Some(launch());
        assert_eq!(
            spec.problems(),
            [
                "harness.voices needs $voice in a list of its own in harness.conversation.arguments, or as a value in harness.terminal.files"
            ]
        );
    }

    #[test]
    fn mistakes_in_a_command_line_are_explained() {
        let mut spec = HarnessSpec {
            program: "assistant".into(),
            task: Some(launch()),
            conversation: None,
            account: None,
            models: None,
            voices: Vec::new(),
            terminal: None,
            owner_only: None,
            tool_result_bytes: None,
            opens: false,
            supply: None,
        };
        assert_eq!(spec.problems(), Vec::<String>::new());
        spec.task = None;
        assert_eq!(spec.problems(), ["harness needs a task or a conversation"]);
        let mut wrong = launch();
        wrong.arguments.push(Argument::Always("$key".into()));
        spec.task = Some(wrong);
        assert_eq!(
            spec.problems(),
            [
                "harness.task.arguments has an unknown placeholder '$key'; use $model, $instructions, $schema, $voice, $toolsUrl or $toolsToken"
            ]
        );
    }
}

use serde::{Deserialize, Serialize};

use super::protocol::Protocol;
use super::supply::Supply;

const MODEL: &str = "$model";
const INSTRUCTIONS: &str = "$instructions";
const SCHEMA: &str = "$schema";
const MOST_ARGUMENTS: usize = 80;
const LONGEST_ARGUMENT: usize = 4096;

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
    pub supply: Option<Supply>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub arguments: Vec<Argument>,
    pub protocol: Protocol,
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

impl Values<'_> {
    fn fill(&self, argument: &str) -> Option<String> {
        match argument {
            MODEL => self.model.filter(|id| model(id)).map(str::to_owned),
            INSTRUCTIONS => self.instructions.map(str::to_owned),
            SCHEMA => self.schema.map(str::to_owned),
            fixed => Some(fixed.to_owned()),
        }
    }
}

impl Launch {
    pub fn arguments(&self, values: Values<'_>) -> Option<Vec<String>> {
        if values.model.is_some_and(|id| !model(id)) {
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

    fn problems(&self, name: &str) -> Vec<String> {
        let protocol = self.protocol.problems();
        let mut out: Vec<String> = protocol.iter().map(|why| format!("harness.{name}.{why}")).collect();
        let texts: Vec<&String> = self
            .arguments
            .iter()
            .flat_map(|argument| match argument {
                Argument::Always(text) => std::slice::from_ref(text),
                Argument::WhenKnown(group) => group.as_slice(),
            })
            .collect();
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
            if wrong.starts_with('$') && ![MODEL, INSTRUCTIONS, SCHEMA].contains(&wrong.as_str()) {
                out.push(format!(
                    "harness.{name}.arguments has an unknown placeholder '{wrong}'; use {MODEL}, {INSTRUCTIONS} or {SCHEMA}"
                ));
            }
        }
        out
    }
}

impl HarnessSpec {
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
        ] {
            out.extend(launch.iter().flat_map(|launch| launch.problems(name)));
        }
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
            ],
            protocol: Protocol::Prompt,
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
                schema: None,
            };
            assert_eq!(launch().arguments(values), None, "{bad}");
        }
    }

    #[test]
    fn mistakes_in_a_command_line_are_explained() {
        let mut spec = HarnessSpec {
            program: "assistant".into(),
            task: Some(launch()),
            conversation: None,
            account: None,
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
            ["harness.task.arguments has an unknown placeholder '$key'; use $model, $instructions or $schema"]
        );
    }
}

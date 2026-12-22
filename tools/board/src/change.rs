use std::fmt::Write as _;

use anyhow::bail;
use serde_json::{Map, Value, json};

use crate::github::Transport;

pub(crate) struct Step {
    mutation: &'static str,
    input: &'static str,
    value: Value,
    says: String,
}

#[derive(Default)]
pub(crate) struct Change {
    steps: Vec<Step>,
}

impl Change {
    pub(crate) fn add(&mut self, mutation: &'static str, input: &'static str, value: Value, says: impl Into<String>) {
        self.steps.push(Step {
            mutation,
            input,
            value,
            says: says.into(),
        });
    }

    pub(crate) fn comment(&mut self, issue: &str, number: u64, text: &str) {
        self.add(
            "addComment",
            "AddCommentInput",
            json!({ "subjectId": issue, "body": text }),
            format!("#{number} comment added"),
        );
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub(crate) fn says(&self) -> Vec<&str> {
        self.steps
            .iter()
            .map(|s| s.says.as_str())
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub(crate) fn document(&self) -> anyhow::Result<(String, Value)> {
        let mut head = Vec::new();
        let mut body = String::new();
        let mut variables = Map::new();
        for (index, step) in self.steps.iter().enumerate() {
            head.push(format!("$v{index}: {}!", step.input));
            write!(
                body,
                " s{index}: {}(input: $v{index}) {{ clientMutationId }}",
                step.mutation
            )?;
            variables.insert(format!("v{index}"), step.value.clone());
        }
        Ok((
            format!("mutation({}) {{{body} }}", head.join(", ")),
            Value::Object(variables),
        ))
    }

    pub(crate) fn send(&self, github: &impl Transport) -> anyhow::Result<()> {
        let (query, variables) = self.document()?;
        let reply = github.send(&query, &variables)?;
        let errors = reply
            .get("errors")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if errors.is_empty() {
            return Ok(());
        }
        let done: Vec<&str> = self
            .steps
            .iter()
            .enumerate()
            .filter(|(index, _)| reply.pointer(&format!("/data/s{index}")).is_some_and(|v| !v.is_null()))
            .map(|(_, step)| step.says.as_str())
            .collect();
        let refused: Vec<&str> = errors
            .iter()
            .filter_map(|e| e.get("message").and_then(Value::as_str))
            .collect();
        let done = if done.is_empty() {
            "nothing changed".to_owned()
        } else {
            format!("these did change: {}", done.join("; "))
        };
        bail!("GitHub refused: {}; {done}", refused.join("; "))
    }
}

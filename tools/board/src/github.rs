use std::io::Write as _;
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};
use serde_json::{Value, json};

pub(crate) const OWNER: &str = "StevenBuglione";
pub(crate) const REPOSITORY: &str = "wordperch";
pub(crate) const PROJECT: u64 = 1;

pub(crate) trait Transport {
    fn send(&self, query: &str, variables: &Value) -> anyhow::Result<Value>;
}

pub(crate) struct Gh;

impl Transport for Gh {
    fn send(&self, query: &str, variables: &Value) -> anyhow::Result<Value> {
        let mut child = Command::new("gh")
            .args(["api", "graphql", "--input", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("starting GitHub CLI: install gh, then run `gh auth login`")?;
        let request = json!({ "query": query, "variables": variables }).to_string();
        child
            .stdin
            .take()
            .context("GitHub CLI took no input")?
            .write_all(request.as_bytes())?;
        let output = child.wait_with_output()?;
        serde_json::from_slice(&output.stdout).map_err(|_| {
            let problem = String::from_utf8_lossy(&output.stderr);
            anyhow::anyhow!("GitHub didn't answer: {}", problem.trim())
        })
    }
}

pub(crate) fn data(mut reply: Value) -> anyhow::Result<Value> {
    if let Some(errors) = reply.get("errors").and_then(Value::as_array)
        && !errors.is_empty()
    {
        let messages: Vec<&str> = errors
            .iter()
            .filter_map(|e| e.get("message").and_then(Value::as_str))
            .collect();
        let hint = if messages.iter().any(|m| m.contains("scope")) {
            " (give gh access with `gh auth refresh -s project`)"
        } else {
            ""
        };
        bail!("GitHub refused: {}{hint}", messages.join("; "));
    }
    Ok(reply.get_mut("data").map_or_default(Value::take))
}
